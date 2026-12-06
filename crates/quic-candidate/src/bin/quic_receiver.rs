//! `quic-receiver LISTEN_PORT SRT_HOST SRT_PORT`: M1b step 8, a measurement only. Accepts the
//! boxes' Multipath QUIC connections and forwards each one's datagrams to the SRT listener (and
//! the listener's answers back), one local socket per connection.
//!
//! Keys: `QUIC_PRIVATE_KEY` (the server's key file, `quic-keygen`), `QUIC_AUTHORIZED_KEYS` (the
//! boxes' public keys, one per line). Transport: `quic_candidate::settings::TransportSettings`.

use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;

use bonding_receiver::server::ServerConfig;
use bytes::Bytes;
use noq::crypto::rustls::QuicServerConfig;
use noq::{Connection, Endpoint, ServerConfig as QuicServer};
use quic_candidate::keys::{KeyFile, read_public_keys};
use quic_candidate::settings::{ReceiverKeys, TransportSettings};
use quic_candidate::tls;
use quic_candidate::transport::transport_config;
use tokio::net::UdpSocket;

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
            eprintln!("quic-receiver: no runtime: {error}");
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
    let config = ServerConfig::from_arguments(arguments).map_err(|error| {
        error
            .to_string()
            .replace("bonding-receiver", "quic-receiver")
    })?;
    let keys = ReceiverKeys::from_environment(read)?;
    let settings = TransportSettings::from_environment(read)?;
    let key = KeyFile::read(&keys.private_key)
        .map_err(|error| format!("{}: {error}", keys.private_key.display()))?;
    let authorized = read_public_keys(&keys.authorized_keys)
        .map_err(|error| format!("{}: {error}", keys.authorized_keys.display()))?;
    let tls = tls::server_config(&key, authorized).map_err(|error| error.to_string())?;
    let crypto = QuicServerConfig::try_from(tls).map_err(|error| error.to_string())?;
    let mut server = QuicServer::with_crypto(Arc::new(crypto));
    server.transport_config(transport_config(&settings));
    let endpoint = Endpoint::server(
        server,
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.listen_port)),
    )
    .map_err(|error| format!("cannot listen on port {}: {error}", config.listen_port))?;
    let srt_address = SocketAddr::V4(config.srt_address);
    eprintln!(
        "quic-receiver: on port {}, SRT at {srt_address}, {settings:?}",
        config.listen_port
    );
    while let Some(incoming) = endpoint.accept().await {
        tokio::spawn(async move {
            match incoming.await {
                Ok(connection) => {
                    eprintln!("quic-receiver: box connected");
                    let reason = forward(&connection, srt_address).await;
                    eprintln!("quic-receiver: box gone: {reason}");
                }
                Err(error) => eprintln!("quic-receiver: handshake failed: {error}"),
            }
        });
    }
    Ok(())
}

/// Forwards one box's stream until its connection is lost.
async fn forward(connection: &Connection, srt_address: SocketAddr) -> String {
    let socket = match UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await {
        Ok(socket) => socket,
        Err(error) => return format!("no local socket: {error}"),
    };
    if let Err(error) = socket.connect(srt_address).await {
        return format!("cannot reach SRT at {srt_address}: {error}");
    }
    let mut buffer = vec![0u8; MAX_SRT_PACKET_BYTES];
    loop {
        tokio::select! {
            datagram = connection.read_datagram() => match datagram {
                Ok(datagram) => { let _ = socket.send(&datagram).await; }
                Err(error) => return error.to_string(),
            },
            received = socket.recv(&mut buffer) => {
                if let Ok(length) = received
                    && let Some(packet) = buffer.get(..length)
                {
                    let _ = connection.send_datagram(Bytes::copy_from_slice(packet));
                }
            }
        }
    }
}
