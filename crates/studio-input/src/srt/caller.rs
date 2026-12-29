//! The caller being listened to.

use core::num::NonZeroU32;
use core::time::Duration;
use std::net::SocketAddr;
use std::time::Instant;

use broadcast_core::Profile;
use broadcast_core::damage::DamageKind;
use srt_runtime::arq::ArqBounds;
use srt_runtime::link::{CallerParams, DeliveredItem, Link, LinkCadence, LinkSetup, LinkTimers};
use srt_runtime::packet::{HandshakePacket, HandshakeType};
use srt_runtime::{HandshakeConfig, NegotiatedParams};

use super::clock::Clock;
use super::{Secret, SrtEvent, SrtOutput};

/// Silent for this long, beyond the time bytes are held, a caller is gone (libsrt: 5 s).
const GONE_AFTER: Duration = Duration::from_secs(5);
/// How often each thing is said, as libsrt does; the last one spares the computing of keys.
const CADENCE: LinkCadence = LinkCadence {
    handshake_retransmit: Duration::from_millis(250),
    keepalive: Duration::from_secs(1),
    km_resend: Duration::from_millis(500),
    kmreq_min_interval: Duration::from_millis(100),
};
/// Packets between two looks at how far the two clocks have drifted apart (libsrt: 1000).
const DRIFT_WINDOW: NonZeroU32 = NonZeroU32::new(1000).unwrap();

/// The caller being listened to.
pub(super) struct Caller {
    pub(super) from: SocketAddr,
    pub(super) heard_at: Instant,
    /// The name it gives itself, told apart from another caller at the same address.
    id: u32,
    /// What let it in, sent again if it asks again: the first may have been lost.
    answer: Vec<u8>,
    clock: Clock,
    link: Link,
    latency: Duration,
    /// It hung up: what it sent before is still given in its time, until then.
    ends_at: Option<Instant>,
}

impl Caller {
    pub(super) fn new(
        clock: Clock,
        now: Instant,
        from: SocketAddr,
        request: &HandshakePacket<'_>,
        terms: NegotiatedParams,
        answer: Vec<u8>,
        secret: &Secret,
    ) -> Self {
        let latency = terms.latency;
        let mut params = CallerParams::new(
            HandshakeConfig::for_profile(Profile::Server),
            terms.own_socket_id,
            request.initial_seq_number,
            LinkTimers {
                cadence: CADENCE,
                handshake_timeout: GONE_AFTER,
                read_idle: latency + GONE_AFTER,
            },
            ArqBounds::for_profile(Profile::Server),
            secret.0.to_vec(),
            DRIFT_WINDOW,
        );
        params.refuse_cleartext = terms.sek.is_some();
        let id = terms.peer_socket_id;
        let setup = LinkSetup::new(terms, request.initial_seq_number, request.timestamp.value());
        Self {
            from,
            heard_at: now,
            id,
            answer,
            clock,
            link: Link::new(clock.at(now), &setup, &params),
            latency,
            ends_at: None,
        }
    }

    /// The answer again, if `request` is this caller asking what it asked before.
    pub(super) fn answer_again(
        &self,
        from: SocketAddr,
        request: &HandshakePacket<'_>,
    ) -> Option<&[u8]> {
        let same = from == self.from
            && request.srt_socket_id == self.id
            && request.handshake_type == HandshakeType::Conclusion;
        same.then_some(self.answer.as_slice())
    }

    pub(super) fn receive(&mut self, now: Instant, datagram: &[u8]) -> Vec<DeliveredItem> {
        self.heard_at = now;
        self.link
            .on_datagram(datagram, self.clock.at(now))
            .into_items()
    }

    /// It says that it ends. The library would throw away what is still held, two seconds of
    /// pictures: it is not told.
    pub(super) fn hang_up(&mut self, now: Instant) {
        self.ends_at.get_or_insert(now + self.latency);
    }

    /// Does what the time asks for.
    pub(super) fn wake(&mut self, now: Instant) -> (Vec<DeliveredItem>, Vec<Vec<u8>>) {
        let mut items = self.link.poll(self.clock.at(now)).into_items();
        let mut datagrams = Vec::new();
        items.extend(
            self.link
                .poll_io(self.clock.at(now), &mut datagrams)
                .into_items(),
        );
        (items, datagrams)
    }

    pub(super) fn is_over(&self, now: Instant) -> bool {
        let empty = self.link.staged_len() == 0;
        self.link.is_ended() || self.ends_at.is_some_and(|end| empty || now >= end)
    }

    /// How long it can be left alone; `None` if nothing is planned.
    pub(super) fn wait(&self, now: Instant) -> Option<Duration> {
        let now = self.clock.at(now);
        let next = self.link.next_deadline(now)?;
        Some(Duration::from_micros(
            next.as_micros().saturating_sub(now.as_micros()),
        ))
    }
}

pub(super) fn tell(items: Vec<DeliveredItem>, output: &mut dyn SrtOutput) {
    for item in items {
        match item {
            DeliveredItem::Payload(payload) => output.tell(SrtEvent::Bytes(payload.as_slice())),
            DeliveredItem::Damage(damage) if damage.kind() == DamageKind::MediaUnitDropped => {
                output.tell(SrtEvent::Lost);
            }
            _ => {}
        }
    }
}
