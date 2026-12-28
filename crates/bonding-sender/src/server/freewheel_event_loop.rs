//! The freewheel sender's only thread: housekeeping, wait for a socket, hand its datagram
//! over, repeat.

use std::net::SocketAddr;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bitrate_control::MAX_REPORT_LEN;
use bonding_protocol::freewheel::{MAX_DATAGRAM_LEN, RecordingStatus, SessionId};
use net_sys::{ReadinessSlot, wait_until_readable};

use crate::freewheel::{HOUSEKEEPING_PERIOD_US, LinkHandle, RecordingTransfer, Sender};

use super::random_bytes::random_bytes;
use super::serve_error::ServeError;
use super::server_lookup::{ServerLookup, next_address};
use super::source_list_watcher::SourceListWatcher;
use super::udp_io::UdpIo;
use super::upload_status::{Connection, UploadStage};

/// Longest wait without a datagram, so housekeeping (keepalives, stall checks) runs on time.
pub const FREEWHEEL_WAKE_INTERVAL: Duration = Duration::from_micros(HOUSEKEEPING_PERIOD_US);

/// How often the sender tells the encoder what the links carry.
pub const CAPACITY_REPORT_PERIOD: Duration = Duration::from_millis(100);

/// Where capacity reports go: a Unix datagram socket the encoder listens on.
#[derive(Debug)]
pub struct CapacityOutput<'a> {
    /// The encoder's socket.
    pub path: &'a Path,
    socket: UnixDatagram,
}

impl<'a> CapacityOutput<'a> {
    /// An unbound socket that sends to `path`.
    ///
    /// # Errors
    /// No Unix socket available.
    pub fn new(path: &'a Path) -> std::io::Result<Self> {
        Ok(Self {
            path,
            socket: UnixDatagram::unbound()?,
        })
    }

    /// Sends one report; a missing or busy encoder is not an error (it reads the next one).
    fn send(&self, sender: &mut Sender, now_us: u64) {
        let mut out = [0u8; MAX_REPORT_LEN];
        if let Some(len) = sender.capacity_report(now_us).encode(&mut out)
            && let Some(report) = out.get(..len)
        {
            let _ = self.socket.send_to(report, self.path);
        }
    }
}

/// How the box is connected, and what the upload does.
fn connection(sender: &Sender) -> (Connection, UploadStage) {
    let connection = if sender.links().any(|link| link.usable) {
        Connection::Connected
    } else if sender.links().any(|link| link.open) {
        Connection::Connecting
    } else {
        Connection::NoNetwork
    };
    let carried = sender
        .links()
        .any(|link| link.usable && link.carries_recordings);
    let stage = match sender.recording().and_then(RecordingTransfer::status) {
        _ if !carried => UploadStage::Waiting,
        None | Some(RecordingStatus::Partial | RecordingStatus::Complete) => UploadStage::Uploading,
        Some(RecordingStatus::DiskFull) => UploadStage::ServerDiskFull,
        Some(RecordingStatus::Refused) => UploadStage::ServerRefuses,
    };
    (connection, stage)
}

/// A random session id, from the system's randomness.
///
/// # Errors
/// No randomness available.
pub fn random_session_id() -> std::io::Result<SessionId> {
    random_bytes().map(SessionId::from_be_bytes)
}

/// No link usable for this long: the server may have moved, its name is looked up again.
pub const SERVER_SILENCE: Duration = Duration::from_secs(30);

/// What changes around the box while it runs, each followed by a thread of its own.
#[derive(Debug)]
pub struct Surroundings {
    /// The modems' addresses.
    pub sources: SourceListWatcher,
    /// The server's address.
    pub server: ServerLookup,
}

impl Surroundings {
    /// Tells `sender` what changed. `silent_since`: when a link was last usable, or the server last
    /// looked up.
    fn apply(&self, sender: &mut Sender, io: &mut UdpIo, silent_since: &mut Instant) {
        if let Some(sources) = self.sources.changed() {
            sender.reload_sources(&sources, io);
        }
        if sender.links().any(|link| link.usable) {
            *silent_since = Instant::now();
        } else if silent_since.elapsed() >= SERVER_SILENCE {
            *silent_since = Instant::now();
            self.server.look_again();
        }
        if let Some(next) = self
            .server
            .found()
            .and_then(|found| next_address(sender.receiver(), &found))
        {
            sender.move_to_receiver(next, io);
        }
    }
}

/// Serves the freewheel transport until `stop` is set. Same shape as the SRTLA loop
/// ([`serve`](super::serve)): what changed around the box (the source list at once on `reload`),
/// housekeeping, wait, then one datagram from the SRT caller and one from each ready link; every [`CAPACITY_REPORT_PERIOD`], a capacity
/// report to `capacity` if there is one. Nothing allocates per packet.
///
/// # Errors
/// See [`ServeError`].
pub fn serve_freewheel(
    sender: &mut Sender,
    io: &mut UdpIo,
    surroundings: &Surroundings,
    wake_interval: Duration,
    reload: &AtomicBool,
    stop: &AtomicBool,
    capacity: Option<&CapacityOutput<'_>>,
) -> Result<(), ServeError> {
    let started = Instant::now();
    let now_us = || u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    let mut buffer = [0u8; MAX_DATAGRAM_LEN];
    let mut slots: Vec<ReadinessSlot> = Vec::new();
    let mut ready_links: Vec<LinkHandle> = Vec::new();
    let report_period_us = u64::try_from(CAPACITY_REPORT_PERIOD.as_micros()).unwrap_or(u64::MAX);
    let mut next_report_us = 0;
    let mut silent_since = Instant::now();
    let mut told = None;
    while !stop.load(Ordering::Relaxed) {
        if reload.swap(false, Ordering::Relaxed) {
            surroundings.sources.read_now();
        }
        surroundings.apply(sender, io, &mut silent_since);
        let seen = connection(sender);
        if told != Some(seen) {
            told = Some(seen);
            io.on_connection(seen.0, seen.1);
        }
        sender.housekeeping(now_us(), io);
        if let Some(capacity) = capacity
            && now_us() >= next_report_us
        {
            capacity.send(sender, now_us());
            next_report_us = now_us() + report_period_us;
        }

        slots.clear();
        slots.push(ReadinessSlot::new(io.listen_socket()));
        slots.extend(
            io.link_sockets()
                .map(|(_, socket)| ReadinessSlot::new(socket)),
        );
        wait_until_readable(&mut slots, wake_interval).map_err(ServeError::Wait)?;

        ready_links.clear();
        ready_links.extend(
            slots
                .iter()
                .skip(1)
                .zip(io.link_sockets())
                .filter(|(slot, _)| slot.is_ready())
                .map(|(_, (link, _))| link),
        );
        if slots.first().is_some_and(ReadinessSlot::is_ready)
            && let Ok((len, SocketAddr::V4(from))) = io.listen_socket().recv_from(&mut buffer)
            && let Some(datagram) = buffer.get(..len)
        {
            sender.handle_srt_datagram(now_us(), from, datagram, io);
        }
        for link in &ready_links {
            let Some(socket) = io.link_socket(*link) else {
                continue;
            };
            if let Ok((len, _)) = socket.recv_from(&mut buffer)
                && let Some(datagram) = buffer.get(..len)
            {
                sender.handle_link_datagram(now_us(), *link, datagram, io);
            }
        }
    }
    Ok(())
}
