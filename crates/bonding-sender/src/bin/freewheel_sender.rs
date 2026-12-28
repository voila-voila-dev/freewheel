//! `freewheel-sender SRT_LISTEN_PORT RECEIVER_HOST RECEIVER_PORT BIND_IPS_FILE`: our own
//! transport (M1b), with the same command line as `bonding-sender`.
//!
//! With `FREEWHEEL_CAPACITY_SOCKET=<path>` in its environment, it also sends a capacity report
//! (`bitrate_control::CapacityReport`, JSON) to that Unix datagram socket every 100 ms, for
//! the encoder's bitrate. With `FREEWHEEL_MAX_VIDEO_BPS` (the encoder's ceiling) and
//! `FREEWHEEL_AUDIO_BPS` too, it probes the links' spare capacity while the encoder is below
//! its ceiling (`bonding_sender::freewheel::ProbeTarget`).
//!
//! With `FREEWHEEL_RECORDINGS_DIR=<directory>`, it uploads the recordings of that directory, oldest
//! first, on the links' spare capacity (the background class); every number of the upload is a
//! `FREEWHEEL_RECORDING_*` variable (`bonding_sender::freewheel::RecordingSettings`), and
//! `FREEWHEEL_RECORDING_LINKS` says which links carry them (all by default). The server says what
//! it already has, so a restart of either side sends only the rest; each recording's id is kept
//! beside it, in `.upload/`. Without it, no upload. `FREEWHEEL_UPLOAD_STATUS=<path>`: where the
//! upload stands, written there every second (`freewheel-upload-status` reads it).
//!
//! It starts without a network, a modem or the server, and keeps trying: the source list is read
//! again when it changes (at once on `SIGHUP`), and the server's name looked up again after 30 s
//! without an answer. Only a wrong setting stops it.
//!
//! Encrypted by default (wire format v1): `FREEWHEEL_PRIVATE_KEY` (the box's key file),
//! `FREEWHEEL_SERVER_PUBLIC_KEY` (the server's public key file), `FREEWHEEL_CIPHER`
//! (`bonding_sender::freewheel::EncryptionSettings`). `FREEWHEEL_PLAINTEXT=1`: v0 in clear,
//! no key.

use std::net::{Ipv4Addr, UdpSocket};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use bitrate_control::ControllerSettings;
use bonding_sender::freewheel::{
    EncryptionSettings, ProbeTarget, RECORDINGS_DIRECTORY_VARIABLE, RecordingSettings, Sender,
};
use bonding_sender::server::{
    CapacityOutput, FREEWHEEL_WAKE_INTERVAL, RecordingFolder, SenderArguments, ServerLookup,
    SourceListWatcher, Surroundings, UPLOAD_STATUS_VARIABLE, UdpIo, random_session_id,
    serve_freewheel,
};

const CAPACITY_SOCKET_VARIABLE: &str = "FREEWHEEL_CAPACITY_SOCKET";
const MAX_VIDEO_VARIABLE: &str = "FREEWHEEL_MAX_VIDEO_BPS";
const AUDIO_VARIABLE: &str = "FREEWHEEL_AUDIO_BPS";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let config = SenderArguments::parse(arguments).map_err(|error| {
        error
            .to_string()
            .replace("bonding-sender", "freewheel-sender")
    })?;
    let session_id = random_session_id().map_err(|error| format!("no randomness: {error}"))?;
    let listen = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, config.listen_port))
        .map_err(|error| format!("cannot listen on port {}: {error}", config.listen_port))?;
    let encryption = EncryptionSettings::from_environment(|name| std::env::var(name).ok())
        .map_err(|error| error.to_string())?;
    let mut io = UdpIo::new(listen);
    let keys = encryption
        .as_ref()
        .map(EncryptionSettings::read_keys)
        .transpose()
        .map_err(|error| error.to_string())?;
    net_sys::catch_hangup().map_err(|error| format!("cannot catch SIGHUP: {error}"))?;
    let capacity_path = std::env::var_os(CAPACITY_SOCKET_VARIABLE).map(PathBuf::from);
    let capacity = capacity_path
        .as_deref()
        .map(CapacityOutput::new)
        .transpose()
        .map_err(|error| format!("cannot open a Unix socket: {error}"))?;
    let probe_target = probe_target()?.filter(|_| capacity.is_some());
    let recording = RecordingSettings::from_environment(|name| std::env::var(name).ok())
        .map_err(|error| error.to_string())?;
    let status = std::env::var_os(UPLOAD_STATUS_VARIABLE)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    if let Some(settings) = &recording {
        let recordings = RecordingFolder::start(settings.directory.clone(), status)
            .map_err(|error| no_thread(&error))?;
        io = io.with_recordings(recordings);
    } else if status.is_some() {
        return Err(format!(
            "{UPLOAD_STATUS_VARIABLE} needs {RECORDINGS_DIRECTORY_VARIABLE}"
        ));
    }
    // Everything the settings can get wrong has been read. From here on the box waits for whatever
    // is missing: its network, its modems, the server's name, the server.
    let surroundings = Surroundings {
        sources: SourceListWatcher::start(config.source_list.clone())
            .map_err(|error| no_thread(&error))?,
        server: ServerLookup::start(config.server.clone()).map_err(|error| no_thread(&error))?,
    };
    let receiver = surroundings
        .server
        .wait()
        .ok_or_else(|| "the server's lookup stopped".to_owned())?;
    let mut sender = Sender::new(session_id, receiver);
    if let Some(keys) = keys {
        sender.enable_encryption(keys);
    }
    if let Some(target) = probe_target {
        sender.enable_probing(target);
    }
    if let Some(settings) = &recording {
        sender.enable_recording(settings);
    }
    eprintln!(
        "freewheel-sender: SRT on port {}, receiver at {receiver}, {}{}{}{}",
        config.listen_port,
        encryption.as_ref().map_or_else(
            || "in clear".to_owned(),
            |settings| format!("encrypted ({})", settings.cipher.name())
        ),
        capacity_path
            .as_deref()
            .map(|path| format!(", capacity to {}", path.display()))
            .unwrap_or_default(),
        probe_target
            .map(|target| format!(", probing up to {} bit/s", target.wanted_capacity_bps))
            .unwrap_or_default(),
        recording
            .as_ref()
            .map(|settings| format!(", uploading {settings:?}"))
            .unwrap_or_default()
    );
    serve_freewheel(
        &mut sender,
        &mut io,
        &surroundings,
        FREEWHEEL_WAKE_INTERVAL,
        net_sys::hangup_flag(),
        &AtomicBool::new(false),
        capacity.as_ref(),
    )
    .map_err(|error| format!("freewheel-sender stopped: {error}"))
}

fn no_thread(error: &std::io::Error) -> String {
    format!("cannot start a thread: {error}")
}

/// What the encoder's ceiling needs, from `FREEWHEEL_MAX_VIDEO_BPS` and `FREEWHEEL_AUDIO_BPS`
/// (both, or none: no probing; empty counts as none), as the encoder's controller counts it.
fn probe_target() -> Result<Option<ProbeTarget>, String> {
    let read = |name: &str| {
        std::env::var(name)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(|value| {
                value
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| format!("{name}={value}: not a bitrate in bit/s"))
            })
            .transpose()
    };
    let (Some(max_video_bps), Some(audio_bps)) = (read(MAX_VIDEO_VARIABLE)?, read(AUDIO_VARIABLE)?)
    else {
        return Ok(None);
    };
    let settings = ControllerSettings::lab(max_video_bps, audio_bps);
    Ok(Some(ProbeTarget {
        stream_max_wire_bps: settings.wire_bps(max_video_bps),
        wanted_capacity_bps: settings.capacity_for_bps(max_video_bps),
    }))
}
