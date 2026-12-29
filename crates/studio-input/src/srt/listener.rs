//! Who is listened to.

use core::time::Duration;
use std::net::SocketAddr;
use std::time::Instant;

use srt_runtime::SrtPacket;
use srt_runtime::packet::{ControlPacket, HandshakePacket};

use super::caller::{Caller, tell};
use super::clock::Clock;
use super::door::Door;
use super::guard::guarded;
use super::{Secret, SrtEvent, SrtOutput, SrtSettings};

/// A caller silent for this long leaves its place to whoever asks. One that is there says something
/// every second at least; one that asks goes on asking for 3 s (libsrt).
pub const SILENT_CALLER: Duration = Duration::from_secs(2);
/// Nothing needs a more frequent look at the time.
const SHORTEST_WAIT: Duration = Duration::from_millis(1);
/// Nor a rarer one.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

/// Listens for one camera: one caller at a time, and always ready for the next. No socket and no
/// clock of its own.
///
/// The caller heard keeps its place as long as it is there: nobody can push a live camera out, and
/// two callers cannot take turns.
pub struct SrtListener {
    clock: Clock,
    secret: Secret,
    door: Door,
    caller: Option<Caller>,
}

impl SrtListener {
    /// Listens to nobody yet.
    #[must_use]
    pub fn new(now: Instant, settings: &SrtSettings, secret: Secret) -> Self {
        Self {
            clock: Clock::new(now),
            door: Door::new(settings, &secret),
            secret,
            caller: None,
        }
    }

    /// Takes a datagram. What is not SRT, or comes from nobody known, is left aside.
    pub fn receive(
        &mut self,
        now: Instant,
        from: SocketAddr,
        datagram: &[u8],
        output: &mut dyn SrtOutput,
    ) {
        let Some(Ok(packet)) = guarded(|| SrtPacket::parse(datagram)) else {
            return;
        };
        if let SrtPacket::Control(ControlPacket::Handshake(request)) = &packet {
            self.take_request(now, from, request, output);
        } else if let Some(caller) = self.caller.as_mut().filter(|caller| caller.from == from) {
            if let SrtPacket::Control(ControlPacket::Shutdown(_)) = packet {
                caller.hang_up(now);
            } else if let Some(items) = guarded(|| caller.receive(now, datagram)) {
                tell(items, output);
            } else {
                self.let_go(output);
            }
        }
    }

    /// Does what the time asks for, and gives how long it can then be left alone.
    pub fn wake(&mut self, now: Instant, output: &mut dyn SrtOutput) -> Duration {
        let Some(caller) = &mut self.caller else {
            return LONGEST_WAIT;
        };
        let done = guarded(|| (caller.wake(now), caller.is_over(now), caller.wait(now)));
        let to = caller.from;
        let Some(((items, datagrams), is_over, wait)) = done else {
            self.let_go(output);
            return LONGEST_WAIT;
        };
        for datagram in &datagrams {
            output.send(datagram, to);
        }
        tell(items, output);
        if is_over {
            self.let_go(output);
        }
        wait.unwrap_or(LONGEST_WAIT)
            .clamp(SHORTEST_WAIT, LONGEST_WAIT)
    }

    fn take_request(
        &mut self,
        now: Instant,
        from: SocketAddr,
        request: &HandshakePacket<'_>,
        output: &mut dyn SrtOutput,
    ) {
        if let Some(caller) = &self.caller {
            if let Some(answer) = caller.answer_again(from, request) {
                output.send(answer, from);
                return;
            }
            if now.saturating_duration_since(caller.heard_at) < SILENT_CALLER {
                return;
            }
        }
        let minute = self.clock.minute(now);
        let Some(Ok(reply)) = guarded(|| self.door.answer(minute, from, request)) else {
            return;
        };
        let Some(answer) = reply.answer else {
            return;
        };
        output.send(&answer, from);
        if let Some(terms) = reply.let_in {
            let caller = guarded(|| {
                Caller::new(self.clock, now, from, request, terms, answer, &self.secret)
            });
            self.let_go(output);
            if caller.is_some() {
                self.caller = caller;
                output.tell(SrtEvent::Arrived);
            }
        }
    }

    fn let_go(&mut self, output: &mut dyn SrtOutput) {
        if self.caller.take().is_some() {
            output.tell(SrtEvent::Left);
        }
    }
}
