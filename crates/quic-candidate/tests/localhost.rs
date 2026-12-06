//! On localhost: the handshake with raw public keys, multipath negotiated, datagrams both
//! ways; a box whose key is not authorised is refused.

#![allow(clippy::unwrap_used)]

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use noq::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use noq::{ClientConfig, Endpoint, ServerConfig};
use quic_candidate::keys::KeyFile;
use quic_candidate::settings::TransportSettings;
use quic_candidate::transport::transport_config;
use quic_candidate::{SERVER_NAME, tls};

fn settings() -> TransportSettings {
    TransportSettings::from_environment(|_| None).unwrap()
}

fn server(server_key: &KeyFile, authorized: Vec<Vec<u8>>) -> Endpoint {
    let crypto =
        QuicServerConfig::try_from(tls::server_config(server_key, authorized).unwrap()).unwrap();
    let mut config = ServerConfig::with_crypto(Arc::new(crypto));
    config.transport_config(transport_config(&settings()));
    Endpoint::server(config, SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).unwrap()
}

fn client(box_key: &KeyFile, server_public: Vec<u8>) -> (Endpoint, ClientConfig) {
    let crypto =
        QuicClientConfig::try_from(tls::client_config(box_key, server_public).unwrap()).unwrap();
    let mut config = ClientConfig::new(Arc::new(crypto));
    config.transport_config(transport_config(&settings()));
    let endpoint = Endpoint::client(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).unwrap();
    (endpoint, config)
}

#[tokio::test]
async fn datagrams_cross_with_known_keys() {
    let server_key = KeyFile::generate().unwrap();
    let box_key = KeyFile::generate().unwrap();
    let server = server(&server_key, vec![box_key.public_spki.clone()]);
    let address = server.local_addr().unwrap();
    let accept = tokio::spawn(async move {
        let connection = server.accept().await.unwrap().await.unwrap();
        let datagram = connection.read_datagram().await.unwrap();
        connection.send_datagram(datagram).unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
    });
    let (endpoint, config) = client(&box_key, server_key.public_spki.clone());
    let connection = endpoint
        .connect_with(config, address, SERVER_NAME)
        .unwrap()
        .await
        .unwrap();
    assert!(connection.is_multipath_enabled());
    connection
        .send_datagram(Bytes::from_static(b"srt packet"))
        .unwrap();
    let echo = tokio::time::timeout(Duration::from_secs(2), connection.read_datagram())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&echo[..], b"srt packet");
    accept.await.unwrap();
}

#[tokio::test]
async fn an_unknown_box_is_refused() {
    let server_key = KeyFile::generate().unwrap();
    let known = KeyFile::generate().unwrap();
    let stranger = KeyFile::generate().unwrap();
    let server = server(&server_key, vec![known.public_spki]);
    let address = server.local_addr().unwrap();
    tokio::spawn(async move {
        if let Some(incoming) = server.accept().await {
            let _ = incoming.await;
        }
    });
    let (endpoint, config) = client(&stranger, server_key.public_spki.clone());
    let result = tokio::time::timeout(
        Duration::from_secs(3),
        endpoint.connect_with(config, address, SERVER_NAME).unwrap(),
    )
    .await
    .unwrap();
    let refused = match result {
        Err(_) => true,
        Ok(connection) => connection.read_datagram().await.is_err(),
    };
    assert!(refused);
}

#[tokio::test]
async fn a_wrong_server_key_is_refused() {
    let server_key = KeyFile::generate().unwrap();
    let box_key = KeyFile::generate().unwrap();
    let impostor = KeyFile::generate().unwrap();
    let server = server(&server_key, vec![box_key.public_spki.clone()]);
    let address = server.local_addr().unwrap();
    tokio::spawn(async move {
        if let Some(incoming) = server.accept().await {
            let _ = incoming.await;
        }
    });
    let (endpoint, config) = client(&box_key, impostor.public_spki);
    let result = tokio::time::timeout(
        Duration::from_secs(3),
        endpoint.connect_with(config, address, SERVER_NAME).unwrap(),
    )
    .await
    .unwrap();
    assert!(result.is_err());
}
