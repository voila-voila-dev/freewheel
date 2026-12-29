//! Who is let in.

use core::time::Duration;
use std::net::SocketAddr;

use broadcast_core::Profile;
use srt_runtime::cookie::{derive_cookie, derive_listener_ids, validate_cookie};
use srt_runtime::handshake_sm::{CryptoConfig, KeySeed};
use srt_runtime::packet::{ControlPacket, ExtensionType, HandshakePacket, HandshakeType};
use srt_runtime::{HandshakeConfig, HandshakeOutput, ListenerHandshake, NegotiatedParams, Result};

use super::{Secret, SrtSettings};

/// Answers handshakes. It remembers nobody: whoever comes back proves with a cookie that it got the
/// first answer, so a crowd of made-up callers costs no memory.
#[derive(Debug)]
pub(super) struct Door {
    config: HandshakeConfig,
    secret: u128,
}

/// What a handshake gets.
#[derive(Debug, Default)]
pub(super) struct Reply {
    pub(super) answer: Option<Vec<u8>>,
    /// The caller is in, on these terms.
    pub(super) let_in: Option<NegotiatedParams>,
}

impl Door {
    pub(super) fn new(settings: &SrtSettings, secret: &Secret) -> Self {
        let mut config =
            HandshakeConfig::for_profile(Profile::Server).with_latency(settings.latency);
        if let Some(passphrase) = &settings.passphrase {
            // Fails on an empty passphrase or a short seed: neither can be.
            config.crypto = KeySeed::new(secret.0.to_vec())
                .and_then(|seed| CryptoConfig::new(passphrase.bytes(), seed))
                .ok();
            debug_assert!(config.crypto.is_some());
        }
        Self {
            config,
            secret: secret.number(),
        }
    }

    pub(super) fn answer(
        &self,
        minute: u32,
        from: SocketAddr,
        request: &HandshakePacket<'_>,
    ) -> Result<Reply> {
        let caller = request.srt_socket_id;
        let (minute, cookie) = match request.handshake_type {
            HandshakeType::Induction => (minute, derive_cookie(&from, caller, minute, self.secret)),
            HandshakeType::Conclusion => {
                let cookie = request.syn_cookie;
                match validate_cookie(&from, caller, cookie, minute, [self.secret]) {
                    Some(origin) => (origin.time_bucket, cookie),
                    None => return Ok(Reply::default()),
                }
            }
            _ => return Ok(Reply::default()),
        };
        let (id, first_packet) = derive_listener_ids(&from, caller, minute, self.secret);
        let mut config = self.config.clone();
        config.initial_seq_number = first_packet;
        // The answer says how long bytes are held here: the longest of the two, or the caller would
        // give up on a lost packet too early.
        config.latency = config.latency.max(asked_latency(request));
        let mut handshake = ListenerHandshake::new(id, cookie, config);
        let first = HandshakePacket {
            handshake_type: HandshakeType::Induction,
            ..request.clone()
        };
        let mut outputs = handshake.feed(&ControlPacket::Handshake(first))?;
        if request.handshake_type == HandshakeType::Conclusion {
            outputs = handshake.feed(&ControlPacket::Handshake(request.clone()))?;
        }
        let mut reply = Reply::default();
        for output in outputs {
            match output {
                HandshakeOutput::Send(answer) => reply.answer = Some(answer),
                HandshakeOutput::Connected(terms) => reply.let_in = Some(terms),
                _ => {}
            }
        }
        Ok(reply)
    }
}

fn asked_latency(request: &HandshakePacket<'_>) -> Duration {
    let asked = request
        .extensions
        .iter()
        .find(|extension| extension.ext_type == ExtensionType::HsReq)
        .and_then(|extension| extension.as_hs_ext_message().ok());
    asked.map_or(Duration::ZERO, |asked| {
        asked.receiver_tsbpd_delay.max(asked.sender_tsbpd_delay)
    })
}
