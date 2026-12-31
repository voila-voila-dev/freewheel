//! The second copy (M2 step 7): the receiver's own store on real files, the archiver, and a storage in memory. Storage
//! down, copy damaged or crash at any point: the server's copy stays until the storage has the same bytes.

mod support;

use std::cell::Cell;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use bonding_protocol::freewheel::{RecordingId, RecordingStatus};
use bonding_receiver::recording::{RecordingKey, RecordingStore};
use bonding_receiver::server::FileDisk;
use bonding_sender::server::{RecordingProgress, UploadStatus};
use recording_archive::{Archiver, CopyDirectory, RecordingNames};
use support::{Dying, MemoryStorage, OperationsLeft};

type TestResult = Result<(), Box<dyn Error>>;

const DAY: Duration = Duration::from_hours(24);
const KEEP_LOCAL: Duration = Duration::from_hours(72);
const SETTLE: Duration = Duration::from_mins(10);
const KEY: RecordingKey = RecordingKey {
    owner: None,
    id: RecordingId::from_bytes([0xA5; RecordingId::LEN]),
};
const NAMED: &str = "plaintext/ride-1.a5a5a5a5.ts";
const NAMED_AGAIN: &str = "plaintext/ride-1.a5a5a5a5-2.ts";
const NAMELESS: &str = "plaintext/a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5.recording";

/// The server: its receiver's store and its archiver, both started again for each use, as after a crash.
struct Server {
    directory: PathBuf,
    storage: MemoryStorage,
    /// Since the test began.
    elapsed: Duration,
    left: OperationsLeft,
    said: Vec<String>,
}

impl Server {
    /// With `recording` whole on its disk, and nothing known of its name.
    fn new(name: &str, recording: &[u8]) -> Result<Self, Box<dyn Error>> {
        let directory =
            std::env::temp_dir().join(format!("freewheel-archive-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        let mut server = Self {
            directory,
            storage: MemoryStorage::default(),
            elapsed: Duration::ZERO,
            left: Rc::new(Cell::new(None)),
            said: Vec::new(),
        };
        server.receive(recording)?;
        Ok(server)
    }

    fn copies(&self) -> PathBuf {
        self.directory.join("copies")
    }

    fn store(&self) -> Result<RecordingStore<FileDisk>, Box<dyn Error>> {
        Ok(RecordingStore::new(FileDisk::new(self.copies(), 0)?))
    }

    /// The box sends what the server says it misses of `recording`.
    fn receive(&mut self, recording: &[u8]) -> TestResult {
        let ended_bytes = Some(recording.len() as u64);
        let mut store = self.store()?;
        for _ in 0..3 {
            let there = store.open(0, KEY, ended_bytes).contiguous_bytes;
            let there = usize::try_from(there)?;
            store.write(0, KEY, there as u64, &recording[there..])?;
            store.sync(0, |key, error| unreachable!("{key:?}: {error}"));
        }
        assert_eq!(
            store.open(0, KEY, ended_bytes).status,
            RecordingStatus::Complete
        );
        Ok(())
    }

    /// The box says what it calls the recording.
    fn name(&self, name: &str) -> TestResult {
        let mut status = UploadStatus::default();
        status.recordings.push(RecordingProgress {
            id: Some(KEY.id),
            name: name.to_owned(),
            bytes: 0,
            safe_bytes: 0,
            safe: false,
            unreadable: false,
        });
        fs::create_dir_all(self.directory.join("boxes"))?;
        fs::write(self.directory.join("boxes/plaintext.json"), status.encode())?;
        Ok(())
    }

    /// The archiver starts and looks once at the recordings; then the receiver lets go what it was asked to.
    fn pass(&mut self) -> TestResult {
        let mut archiver = Archiver::new(
            Dying {
                inner: CopyDirectory::open(self.copies())?,
                left: Rc::clone(&self.left),
            },
            Dying {
                inner: std::mem::take(&mut self.storage),
                left: Rc::clone(&self.left),
            },
            RecordingNames::new(Some(self.directory.join("boxes"))),
            SETTLE,
            KEEP_LOCAL,
        );
        let now = SystemTime::now() + self.elapsed;
        let said = &mut self.said;
        let result = archiver.pass(|| now, |sentence| said.push(sentence.to_owned()));
        if let Err(error) = result {
            said.push(error.to_string());
        }
        self.storage = std::mem::take(&mut archiver.storage_mut().inner);
        self.store()?.remove_leaving(0, |_, _| {});
        Ok(())
    }

    fn after(&mut self, time: Duration) -> &mut Self {
        self.elapsed += time;
        self
    }

    /// The server's copy, if it still has it.
    fn local(&self) -> Option<Vec<u8>> {
        fs::read(
            self.copies()
                .join(format!("plaintext/{}.recording", KEY.id)),
        )
        .ok()
    }

    /// The names the storage has, unfinished files included.
    fn stored(&self) -> Vec<&str> {
        self.storage.files.keys().map(String::as_str).collect()
    }

    /// Wherever things stand: `recording` is whole on the server or on the storage, and the box is told so.
    fn assert_kept(&self, recording: &[u8], when: &str) -> TestResult {
        let on_storage = self
            .storage
            .files
            .iter()
            .any(|(path, bytes)| !path.ends_with(".partial") && bytes == recording);
        assert!(
            on_storage || self.local().as_deref() == Some(recording),
            "{when}: lost"
        );
        let stored = self.store()?.open(0, KEY, Some(recording.len() as u64));
        assert_eq!(stored.status, RecordingStatus::Complete, "{when}");
        assert_eq!(stored.contiguous_bytes, recording.len() as u64, "{when}");
        Ok(())
    }

    fn end(self) -> TestResult {
        fs::remove_dir_all(&self.directory)?;
        Ok(())
    }
}

fn recording(len: usize) -> Vec<u8> {
    let mut state = 0x5EED_u64;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

#[test]
fn a_recording_is_copied_checked_and_leaves_three_days_later() -> TestResult {
    let ride = recording(10_000);
    let mut server = Server::new("whole", &ride)?;
    server.name("ride-1.ts")?;
    server.pass()?;
    assert_eq!(server.stored(), [""; 0], "it may still grow");

    server.after(SETTLE).pass()?;
    assert_eq!(server.stored(), [NAMED]);
    assert_eq!(server.storage.files[NAMED], ride);
    server.after(Duration::from_hours(71)).pass()?;
    assert_eq!(server.local().as_ref(), Some(&ride), "not yet");

    server.after(Duration::from_hours(2)).pass()?;
    assert_eq!(server.local(), None);
    server.assert_kept(&ride, "moved")?;
    let said = server.said.len();
    server.after(DAY).pass()?;
    assert_eq!(server.stored(), [NAMED], "nothing is deleted there");
    assert_eq!(server.storage.uploads, 1);
    assert_eq!(server.said.len(), said, "nothing left to do");
    server.end()
}

#[test]
fn a_storage_that_is_down_costs_nothing_but_time() -> TestResult {
    let ride = recording(10_000);
    let mut server = Server::new("down", &ride)?;
    server.name("ride-1.ts")?;
    server.storage.down = true;
    for _ in 0..10 {
        server.after(DAY).pass()?;
        assert_eq!(server.local().as_ref(), Some(&ride));
    }
    // Cut in the middle, it goes on from there.
    server.storage.down = false;
    server.storage.cut_uploads = 3;
    for _ in 0..4 {
        server.pass()?;
    }
    assert_eq!(server.stored(), [NAMED]);
    assert_eq!(server.storage.bytes_sent, ride.len());

    // Down again when the copy could leave.
    server.storage.down = true;
    server.after(KEEP_LOCAL).pass()?;
    assert_eq!(server.local().as_ref(), Some(&ride));
    server.storage.down = false;
    server.pass()?;
    assert_eq!(server.local(), None);
    server.assert_kept(&ride, "moved")?;
    server.end()
}

#[test]
fn a_copy_damaged_on_its_way_is_never_taken_for_the_recording() -> TestResult {
    let ride = recording(10_000);
    let mut server = Server::new("damaged-upload", &ride)?;
    server.name("ride-1.ts")?;
    server.storage.damaged_uploads = 3;
    server.after(SETTLE);
    for _ in 0..3 {
        server.pass()?;
        assert!(!server.storage.files.contains_key(NAMED));
        assert_eq!(server.local().as_ref(), Some(&ride));
    }
    server.pass()?;
    assert_eq!(server.storage.files[NAMED], ride);
    server.end()
}

#[test]
fn a_copy_damaged_or_gone_on_the_storage_keeps_the_servers_there() -> TestResult {
    let ride = recording(10_000);
    let mut server = Server::new("damaged-there", &ride)?;
    server.name("ride-1.ts")?;
    server.after(SETTLE).pass()?;
    server
        .storage
        .files
        .entry(NAMED.to_owned())
        .and_modify(|bytes| bytes[5_000] ^= 1);
    server.after(KEEP_LOCAL).pass()?;
    assert_eq!(server.local().as_ref(), Some(&ride), "damaged: it stays");
    server.pass()?;
    assert_eq!(server.stored(), [NAMED_AGAIN, NAMED], "nor is it erased");
    assert_eq!(server.storage.files[NAMED_AGAIN], ride);

    server.storage.files.clear();
    server.after(KEEP_LOCAL).pass()?;
    assert_eq!(server.local().as_ref(), Some(&ride), "gone: it stays");
    server.pass()?;
    assert_eq!(server.storage.files[NAMED], ride);
    server.after(KEEP_LOCAL).pass()?;
    assert_eq!(server.local(), None);
    server.assert_kept(&ride, "moved")?;
    server.end()
}

#[test]
fn a_recording_without_a_name_gets_it_when_the_box_says_it() -> TestResult {
    let ride = recording(10_000);
    let mut server = Server::new("names", &ride)?;
    server.after(SETTLE).pass()?;
    assert_eq!(server.stored(), [NAMELESS]);
    server.name("ride-1.part")?;
    server.pass()?;
    assert_eq!(server.stored(), ["plaintext/ride-1.a5a5a5a5.part"]);
    // The camera names it when it closes it.
    server.name("ride-1.ts")?;
    server.pass()?;
    assert_eq!(server.stored(), [NAMED]);
    assert_eq!(server.storage.uploads, 1, "renamed there, not sent again");
    // The box no longer knows it: its name stays.
    fs::remove_dir_all(server.directory.join("boxes"))?;
    server.pass()?;
    assert_eq!(server.stored(), [NAMED]);
    server.after(KEEP_LOCAL).pass()?;
    assert_eq!(server.local(), None);
    server.assert_kept(&ride, "moved")?;
    server.end()
}

#[test]
fn a_recording_that_grows_after_it_was_archived_is_archived_again() -> TestResult {
    let longer = recording(15_000);
    let ride = &longer[..10_000];
    let mut server = Server::new("grown", ride)?;
    server.name("ride-1.ts")?;
    server.after(SETTLE).pass()?;
    server.receive(&longer)?;
    server.pass()?;
    assert_eq!(server.stored(), [NAMED_AGAIN, NAMED], "both are kept");
    assert_eq!(server.storage.files[NAMED_AGAIN], longer);
    server.after(KEEP_LOCAL).pass()?;
    assert_eq!(server.local(), None);
    server.assert_kept(&longer, "moved")?;

    // It grows once moved: received whole again, archived again.
    let longest = recording(20_000);
    server.receive(&longest)?;
    assert_eq!(server.local().as_ref(), Some(&longest));
    server.pass()?;
    server.assert_kept(&longest, "archived again")?;
    assert_eq!(server.stored().len(), 3);
    server.end()
}

/// The server dies after every possible number of operations of the archiver, on the disk or on the storage, at every stage
/// of a recording's life, some uploads being cut half way: it is always whole somewhere, and always ends up archived.
#[test]
fn a_crash_at_any_moment_never_loses_a_recording() -> TestResult {
    let ride = recording(5_000);
    let mut deaths = 0;
    for (cut_uploads, named_late) in [(0, false), (0, true), (2, false), (2, true)] {
        for operations in 0..40 {
            let when =
                format!("{operations} operations, {cut_uploads} cuts, named late {named_late}");
            let mut server = Server::new("crash", &ride)?;
            if !named_late {
                server.name("ride-1.ts")?;
            }
            server.storage.cut_uploads = cut_uploads;
            server.left.set(Some(operations));
            server.after(SETTLE);
            for stage in 0..8 {
                server.pass()?;
                server.assert_kept(&ride, &when)?;
                if server.left.get() == Some(0) {
                    // Dead: it starts again, without a limit.
                    deaths += 1;
                    server.left.set(None);
                }
                if stage == 3 {
                    server.name("ride-1.ts")?;
                    server.after(KEEP_LOCAL);
                }
            }
            assert_eq!(server.local(), None, "{when}: {:?}", server.said);
            assert_eq!(server.stored(), [NAMED], "{when}");
            assert_eq!(server.storage.files[NAMED], ride, "{when}");
            server.end()?;
        }
    }
    assert!(deaths > 60, "{deaths} deaths: the test covers something");
    Ok(())
}

#[test]
fn two_archivers_do_not_work_together() -> TestResult {
    let server = Server::new("two", &recording(10))?;
    let first = CopyDirectory::open(server.copies())?;
    let second = CopyDirectory::open(server.copies()).map_err(|error| error.kind());
    assert_eq!(second.err(), Some(std::io::ErrorKind::WouldBlock));
    drop(first);
    assert!(CopyDirectory::open(server.copies()).is_ok());
    server.end()
}
