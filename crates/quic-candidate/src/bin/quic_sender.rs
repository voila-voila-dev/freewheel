//! `quic-sender SRT_LISTEN_PORT RECEIVER_HOST RECEIVER_PORT BIND_IPS_FILE`: M1b step 8, a
//! measurement only. The SRT stream over one Multipath QUIC connection, one path per modem
//! (each bound to its modem's source address, reread on `SIGHUP`), as datagrams that QUIC never
//! resends (SRT does). noq as it is: its own path order, its own congestion control.
//!
//! Keys: `QUIC_PRIVATE_KEY` (the box's key file, `quic-keygen`), `QUIC_SERVER_PUBLIC_KEY` (the
//! server's public key file). Transport: `quic_candidate::settings::TransportSettings`
//! (`QUIC_SEND_BUFFER_BYTES`, `QUIC_KEEP_ALIVE_MS`, `QUIC_PATH_IDLE_TIMEOUT_MS`). With
//! `FREEWHEEL_CAPACITY_SOCKET=<path>`, a capacity report every 100 ms, as `freewheel-sender`.
//!
//! The handshake leaves on the box's default route; once a path per modem is up, that first
//! path is closed.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bitrate_control::MAX_REPORT_LEN;
use bonding_sender::server::{SenderConfig, read_source_list};
use bytes::Bytes;
use noq::crypto::rustls::QuicClientConfig;
use noq::{ClientConfig, Connection, Endpoint, FourTuple, PathId, PathStatus};
use quic_candidate::capacity::{PathCapacity, bits_per_second, capacity_report};
use quic_candidate::keys::{KeyFile, read_public_keys};
use quic_candidate::settings::{SenderKeys, TransportSettings};
use quic_candidate::transport::transport_config;
use quic_candidate::{SERVER_NAME, tls};
use tokio::net::UdpSocket;
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::MissedTickBehavior;

/// How often a missing path is opened again, and dead ones forgotten.
const REOPEN_INTERVAL: Duration = Duration::from_millis(500);
/// How often the encoder hears the capacity, as `freewheel-sender`.
const CAPACITY_INTERVAL: Duration = Duration::from_millis(100);
/// A handshake that has not finished by then is started again (the first Initial may be lost).
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(3);
/// A path opened this long ago that has received nothing is closed and opened again: one opened
/// while its modem was still cut is never validated, and noq keeps it open (lab, 2026-12-06).
const VALIDATION_TIMEOUT: Duration = Duration::from_secs(2);
/// How often each path's state goes to the log, for reading a run afterwards.
const PATH_LOG_INTERVAL: Duration = Duration::from_secs(1);
/// Largest SRT packet, with room to spare.
const MAX_SRT_PACKET_BYTES: usize = 2048;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("quic-sender: no runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(run(&arguments)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(arguments: &[String]) -> Result<(), String> {
    let read = |name: &str| std::env::var(name).ok();
    let config = SenderConfig::from_arguments(arguments)
        .map_err(|error| error.to_string().replace("bonding-sender", "quic-sender"))?;
    let receiver = SocketAddr::V4(
        *config
            .receivers
            .first()
            .ok_or_else(|| "no address for the receiver".to_owned())?,
    );
    let keys = SenderKeys::from_environment(read)?;
    let settings = TransportSettings::from_environment(read)?;
    let key = KeyFile::read(&keys.private_key)
        .map_err(|error| format!("{}: {error}", keys.private_key.display()))?;
    let server_key = read_public_keys(&keys.server_public_key)
        .map_err(|error| format!("{}: {error}", keys.server_public_key.display()))?
        .into_iter()
        .next()
        .ok_or_else(|| format!("{}: no key", keys.server_public_key.display()))?;
    let tls = tls::client_config(&key, server_key).map_err(|error| error.to_string())?;
    let crypto = QuicClientConfig::try_from(tls).map_err(|error| error.to_string())?;
    let mut client = ClientConfig::new(Arc::new(crypto));
    client.transport_config(transport_config(&settings));

    let endpoint = Endpoint::client(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)))
        .map_err(|error| format!("cannot open the QUIC socket: {error}"))?;
    let srt = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, config.listen_port))
        .await
        .map_err(|error| format!("cannot listen on port {}: {error}", config.listen_port))?;
    let capacity = std::env::var_os("FREEWHEEL_CAPACITY_SOCKET").map(PathBuf::from);
    let capacity_socket = UnixDatagram::unbound().ok();
    let mut hangup = signal(SignalKind::hangup()).map_err(|error| format!("SIGHUP: {error}"))?;
    eprintln!(
        "quic-sender: SRT on port {}, receiver at {receiver}, {settings:?}{}",
        config.listen_port,
        capacity
            .as_deref()
            .map(|path| format!(", capacity to {}", path.display()))
            .unwrap_or_default()
    );

    let mut srt_peer: Option<SocketAddr> = None;
    loop {
        let Some(connection) = connect(&endpoint, &client, receiver).await else {
            tokio::time::sleep(REOPEN_INTERVAL).await;
            continue;
        };
        eprintln!(
            "quic-sender: connected (multipath {})",
            connection.is_multipath_enabled()
        );
        let reason = carry(
            &connection,
            &srt,
            &mut srt_peer,
            &config.source_list,
            receiver,
            capacity.as_deref().zip(capacity_socket.as_ref()),
            &mut hangup,
        )
        .await;
        eprintln!("quic-sender: connection lost: {reason}");
    }
}

/// One handshake, given up after [`HANDSHAKE_TIMEOUT`].
async fn connect(
    endpoint: &Endpoint,
    client: &ClientConfig,
    receiver: SocketAddr,
) -> Option<Connection> {
    let connecting = match endpoint.connect_with(client.clone(), receiver, SERVER_NAME) {
        Ok(connecting) => connecting,
        Err(error) => {
            eprintln!("quic-sender: cannot connect: {error}");
            return None;
        }
    };
    match tokio::time::timeout(HANDSHAKE_TIMEOUT, connecting).await {
        Ok(Ok(connection)) => Some(connection),
        Ok(Err(error)) => {
            eprintln!("quic-sender: handshake failed: {error}");
            None
        }
        Err(_) => {
            eprintln!("quic-sender: handshake timed out, again");
            None
        }
    }
}

/// Counts over one capacity interval.
#[derive(Default)]
struct Counters {
    sent_bytes: u64,
    dropped_bytes: u64,
}

/// Carries the stream on `connection` until it is lost.
async fn carry(
    connection: &Connection,
    srt: &UdpSocket,
    srt_peer: &mut Option<SocketAddr>,
    source_list: &Path,
    receiver: SocketAddr,
    capacity: Option<(&Path, &UnixDatagram)>,
    hangup: &mut tokio::signal::unix::Signal,
) -> String {
    let mut sources = read_source_list(source_list).unwrap_or_default();
    let mut paths: HashMap<Ipv4Addr, OpenedPath> = HashMap::new();
    let mut first_path_open = true;
    let mut reopen = tokio::time::interval(REOPEN_INTERVAL);
    let mut report = tokio::time::interval(CAPACITY_INTERVAL);
    let mut path_log = tokio::time::interval(PATH_LOG_INTERVAL);
    for timer in [&mut reopen, &mut report, &mut path_log] {
        timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
    }
    let mut counters = Counters::default();
    let mut last_report = Instant::now();
    let mut buffer = vec![0u8; MAX_SRT_PACKET_BYTES];
    loop {
        tokio::select! {
            from_srt = srt.recv_from(&mut buffer) => {
                let Ok((length, from)) = from_srt else { continue };
                *srt_peer = Some(from);
                let Some(packet) = buffer.get(..length) else { continue };
                let length_bytes = u64::try_from(length).unwrap_or(0);
                if connection.datagram_send_buffer_space() < length {
                    counters.dropped_bytes += length_bytes;
                }
                if connection.send_datagram(Bytes::copy_from_slice(packet)).is_ok() {
                    counters.sent_bytes += length_bytes;
                }
            }
            datagram = connection.read_datagram() => {
                match datagram {
                    Ok(datagram) => {
                        if let Some(peer) = *srt_peer {
                            let _ = srt.send_to(&datagram, peer).await;
                        }
                    }
                    Err(error) => return error.to_string(),
                }
            }
            _ = reopen.tick() => maintain_paths(connection, &sources, &mut paths, receiver, &mut first_path_open),
            _ = path_log.tick() => log_paths(connection, &paths),
            _ = report.tick() => {
                if let Some((path, socket)) = capacity {
                    let now = Instant::now();
                    let interval = now.duration_since(last_report);
                    last_report = now;
                    let live: Vec<PathCapacity> = paths
                        .values()
                        .filter_map(|opened| connection.path_stats(opened.id))
                        .map(|stats| PathCapacity {
                            bandwidth_estimate_bps: stats.bandwidth_estimate,
                            congestion_window_bytes: stats.cwnd,
                            round_trip: stats.rtt,
                        })
                        .collect();
                    let report = capacity_report(
                        &live,
                        bits_per_second(counters.sent_bytes, interval),
                        bits_per_second(counters.dropped_bytes, interval),
                    );
                    counters = Counters::default();
                    let mut out = [0u8; MAX_REPORT_LEN];
                    if let Some(length) = report.encode(&mut out)
                        && let Some(bytes) = out.get(..length)
                    {
                        let _ = socket.send_to(bytes, path);
                    }
                }
            }
            _ = hangup.recv() => {
                sources = read_source_list(source_list).unwrap_or_default();
                paths.retain(|source, opened| {
                    let keep = sources.contains(source);
                    if !keep && let Some(path) = connection.path(opened.id) {
                        let _ = path.close();
                    }
                    keep
                });
                eprintln!("quic-sender: sources reloaded, {} addresses", sources.len());
            }
        }
    }
}

/// One line per path: source, id, round trip, window, noq's estimate, bytes sent and lost.
fn log_paths(connection: &Connection, paths: &HashMap<Ipv4Addr, OpenedPath>) {
    let mut sources: Vec<_> = paths.iter().collect();
    sources.sort_by_key(|(source, _)| **source);
    let line: Vec<String> = sources
        .into_iter()
        .map(
            |(source, OpenedPath { id, .. })| match connection.path_stats(*id) {
                Some(stats) => format!(
                    "{source} #{id} rtt={}ms cwnd={} bw={} tx={} lost={}",
                    stats.rtt.as_millis(),
                    stats.cwnd,
                    stats.bandwidth_estimate.unwrap_or(0),
                    stats.udp_tx.bytes,
                    stats.lost_bytes,
                ),
                None => format!("{source} #{id} gone"),
            },
        )
        .collect();
    eprintln!("quic-sender: paths {}", line.join(" | "));
}

/// A path the sender opened for one source.
struct OpenedPath {
    id: PathId,
    opened_at: Instant,
}

impl OpenedPath {
    /// Whether the path still counts: open, and validated or still within [`VALIDATION_TIMEOUT`].
    fn alive(&self, connection: &Connection, now: Instant) -> bool {
        let Some(path) = connection.path(self.id) else {
            return false;
        };
        if path.status().is_err() {
            return false;
        }
        let answered = connection
            .path_stats(self.id)
            .is_some_and(|stats| stats.udp_rx.datagrams > 0);
        if answered || now.duration_since(self.opened_at) < VALIDATION_TIMEOUT {
            return true;
        }
        let _ = path.close();
        false
    }
}

/// Forgets dead paths (closing those never validated), opens one for each source without one,
/// and closes the handshake's path once a modem path has answered.
fn maintain_paths(
    connection: &Connection,
    sources: &[Ipv4Addr],
    paths: &mut HashMap<Ipv4Addr, OpenedPath>,
    receiver: SocketAddr,
    first_path_open: &mut bool,
) {
    let now = Instant::now();
    paths.retain(|_, opened| opened.alive(connection, now));
    for &source in sources {
        if paths.contains_key(&source) {
            continue;
        }
        let network = FourTuple::new(receiver, Some(IpAddr::V4(source)));
        if let Some(id) = connection
            .open_path(network, PathStatus::Available)
            .path_id()
        {
            paths.insert(source, OpenedPath { id, opened_at: now });
        }
    }
    let established = paths.values().any(|opened| {
        connection
            .path_stats(opened.id)
            .is_some_and(|stats| stats.udp_rx.datagrams > 0)
    });
    if *first_path_open
        && established
        && let Some(path) = connection.path(PathId::ZERO)
        && path.close().is_ok()
    {
        *first_path_open = false;
        eprintln!(
            "quic-sender: handshake path closed, {} modem paths",
            paths.len()
        );
    }
}
