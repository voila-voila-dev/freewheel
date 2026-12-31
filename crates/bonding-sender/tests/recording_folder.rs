//! A directory of recordings goes up by itself (M1b step 9): real files, real sockets on
//! localhost, our sender and our receiver.

use std::error::Error;
use std::fs;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use bonding_receiver::freewheel::RecordingSettings as ReceiverRecordingSettings;
use bonding_sender::freewheel::{RecordingSettings, SafeRecording, Sender};
use bonding_sender::server::{
    Connection, RecordingFolder, ServerLookup, ServerName, SourceListWatcher, Surroundings, UdpIo,
    UploadStage, UploadStatus, random_session_id, serve_freewheel,
};

type TestResult = Result<(), Box<dyn Error>>;

const WAKE: Duration = Duration::from_millis(2);
const PATIENCE: Duration = Duration::from_secs(90);

fn temporary_directory(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let directory =
        std::env::temp_dir().join(format!("freewheel-folder-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory)?;
    Ok(directory)
}

fn random_bytes(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

/// Waits until `folder` says something `wanted` accepts.
fn wait_for(
    folder: &mut RecordingFolder,
    wanted: impl Fn(Option<SafeRecording>) -> bool,
) -> Option<SafeRecording> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let current = folder.current();
        if wanted(current) {
            return current;
        }
        assert!(Instant::now() < deadline, "still {current:?}");
        thread::sleep(Duration::from_millis(5));
    }
}

fn of_length(bytes: u64) -> impl Fn(Option<SafeRecording>) -> bool {
    move |recording| recording.is_some_and(|recording| recording.bytes == bytes)
}

#[test]
fn a_recording_keeps_its_id_across_restarts_growth_and_a_new_name() -> TestResult {
    let directory = temporary_directory("id")?;
    let mut folder = RecordingFolder::start(directory.clone(), None)?;
    assert_eq!(folder.current(), None);
    fs::write(directory.join("ride.part"), [1; 100])?;
    let first = wait_for(&mut folder, of_length(100)).ok_or("none")?;
    let mut bytes = [0; 10];
    assert_eq!(folder.read_at(90, &mut bytes), Ok(()));
    assert_eq!(bytes, [1; 10]);
    drop(folder);

    fs::rename(directory.join("ride.part"), directory.join("ride.ts"))?;
    let mut grown = fs::OpenOptions::new()
        .append(true)
        .open(directory.join("ride.ts"))?;
    std::io::Write::write_all(&mut grown, &[2; 50])?;
    let mut folder = RecordingFolder::start(directory.clone(), None)?;
    let again = wait_for(&mut folder, of_length(150)).ok_or("none")?;
    assert_eq!(again.id, first.id);

    // A damaged id is a new one.
    drop(folder);
    for entry in fs::read_dir(directory.join(".upload"))? {
        fs::write(entry?.path(), "zz")?;
    }
    let mut folder = RecordingFolder::start(directory.clone(), None)?;
    let damaged = wait_for(&mut folder, of_length(150)).ok_or("none")?;
    assert_ne!(damaged.id, first.id);
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn another_recording_under_the_same_name_gets_another_id() -> TestResult {
    let directory = temporary_directory("replaced")?;
    let path = directory.join("ride.ts");
    fs::write(&path, [1; 100])?;
    let mut folder = RecordingFolder::start(directory.clone(), None)?;
    let first = wait_for(&mut folder, of_length(100)).ok_or("none")?;

    // Emptied, then written again.
    fs::write(&path, [2; 60])?;
    let emptied = wait_for(&mut folder, of_length(60)).ok_or("none")?;
    assert_ne!(emptied.id, first.id);

    // Another file takes its name.
    let other = directory.join(".other");
    fs::write(&other, [3; 200])?;
    fs::rename(&other, &path)?;
    let replaced = wait_for(&mut folder, of_length(200)).ok_or("none")?;
    assert_ne!(replaced.id, emptied.id);
    let mut byte = [0];
    assert_eq!(folder.read_at(0, &mut byte), Ok(()));
    assert_eq!(byte, [3], "read from the new file");

    // The server knows another one under this id.
    folder.renew_id();
    let renewed = wait_for(&mut folder, |recording| {
        recording.is_some_and(|recording| recording.id != replaced.id)
    });
    assert_eq!(renewed.map(|recording| recording.bytes), Some(200));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

#[test]
fn an_unreadable_recording_is_left_aside() -> TestResult {
    let directory = temporary_directory("unreadable")?;
    let locked = directory.join("a.ts");
    fs::write(&locked, [1; 10])?;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))?;
    if fs::File::open(&locked).is_ok() {
        // Run as root (the CI's containers): nothing is unreadable.
        return Ok(());
    }
    thread::sleep(Duration::from_millis(20));
    fs::write(directory.join("b.ts"), [2; 20])?;
    let mut folder = RecordingFolder::start(directory.clone(), None)?;
    wait_for(&mut folder, of_length(20));
    fs::remove_dir_all(&directory)?;
    Ok(())
}

/// A box or a server, on a thread of its own.
struct Running {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Running {
    fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

fn start_server(
    address: SocketAddrV4,
    srt: SocketAddrV4,
    copies: &Path,
) -> Result<Running, Box<dyn Error>> {
    let mut settings = ReceiverRecordingSettings::new(copies.to_path_buf());
    // Whatever room this machine has left.
    settings.reserve_bytes = 0;
    let writer = bonding_receiver::server::RecordingWriter::start(&settings)?;
    let mut io =
        bonding_receiver::server::UdpIo::new(UdpSocket::bind(address)?, srt).with_recording(writer);
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let thread = thread::spawn(move || {
        let _ = bonding_receiver::server::serve_freewheel(
            &mut io,
            WAKE,
            &stopped,
            Some(&settings),
            None,
        );
    });
    Ok(Running { stop, thread })
}

fn start_box(server: SocketAddrV4, recordings: &Path) -> Result<Running, Box<dyn Error>> {
    let mut io = UdpIo::new(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?).with_recordings(
        RecordingFolder::start(
            recordings.to_path_buf(),
            Some(recordings.with_extension("status")),
        )?,
    );
    let sources = recordings.with_extension("sources");
    fs::write(&sources, "127.0.0.1\n")?;
    let surroundings = Surroundings {
        sources: SourceListWatcher::start(sources)?,
        server: ServerLookup::start(ServerName {
            host: server.ip().to_string(),
            port: server.port(),
        })?,
    };
    // The server moved since the name was last looked up: the box finds it by itself.
    let elsewhere = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9);
    let mut sender = Sender::new(random_session_id()?, elsewhere);
    sender.enable_recording(&RecordingSettings::new(recordings.to_path_buf()));
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let thread = thread::spawn(move || {
        let _ = serve_freewheel(
            &mut sender,
            &mut io,
            &surroundings,
            WAKE,
            &AtomicBool::new(false),
            &stopped,
            None,
        );
    });
    Ok(Running { stop, thread })
}

/// The whole copies on the server, sorted.
fn whole_copies(copies: &Path) -> Vec<Vec<u8>> {
    let mut whole: Vec<Vec<u8>> = fs::read_dir(copies.join("plaintext"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|it| it == "recording"))
        .filter_map(|entry| fs::read(entry.path()).ok())
        .collect();
    whole.sort();
    whole
}

#[test]
fn every_recording_goes_up_whatever_restarts_and_new_ones_are_found() -> TestResult {
    let work = temporary_directory("all")?;
    let (recordings, copies) = (work.join("box"), work.join("server"));
    fs::create_dir_all(&recordings)?;
    let srt = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    let SocketAddr::V4(srt_address) = srt.local_addr()? else {
        return Err("not IPv4".into());
    };
    let free = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    let SocketAddr::V4(server_address) = free.local_addr()? else {
        return Err("not IPv4".into());
    };
    drop(free);

    let mut expected: Vec<Vec<u8>> = (0..4)
        .map(|index| random_bytes(700_000 + index * 1_111, 10 + index as u64))
        .collect();
    for (index, bytes) in expected.iter().enumerate() {
        fs::write(recordings.join(format!("ride-{index}.ts")), bytes)?;
    }
    fs::write(recordings.join(".hidden"), b"not a recording")?;
    // The server comes late, then both restart at some point of the upload.
    let sending = start_box(server_address, &recordings)?;
    thread::sleep(Duration::from_millis(300));
    let server = start_server(server_address, srt_address, &copies)?;
    thread::sleep(Duration::from_millis(700));
    sending.stop();
    server.stop();
    let server = start_server(server_address, srt_address, &copies)?;
    let sending = start_box(server_address, &recordings)?;
    let late = random_bytes(300_000, 99);
    fs::write(recordings.join("late.ts"), &late)?;
    expected.push(late);
    expected.sort();

    let deadline = Instant::now() + PATIENCE;
    while whole_copies(&copies).len() < expected.len() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
    let status = recordings.with_extension("status");
    let all_safe = loop {
        let status = UploadStatus::decode(&fs::read_to_string(&status)?).ok_or("no status")?;
        if status.stage == UploadStage::AllSafe || Instant::now() > deadline {
            break status;
        }
        thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(all_safe.connection, Connection::Connected);
    assert_eq!(all_safe.safe_recordings(), 5, "{all_safe}");
    // The status names each copy the server has.
    for recording in &all_safe.recordings {
        let id = recording.id.ok_or("no id")?;
        let copy = copies.join("plaintext").join(format!("{id}.recording"));
        assert!(
            fs::read(copy)? == fs::read(recordings.join(&recording.name))?,
            "{} is not {id}",
            recording.name
        );
    }
    sending.stop();
    server.stop();
    assert!(
        whole_copies(&copies) == expected,
        "every copy, and no other"
    );
    fs::remove_dir_all(&work)?;
    Ok(())
}
