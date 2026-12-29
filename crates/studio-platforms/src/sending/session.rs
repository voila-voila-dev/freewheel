//! One connection to a platform, from its opening to its end.

use std::time::{Duration, Instant};

use super::connection::Connection;
use super::destination::{Shared, Target};
use super::{Problem, SendingState};
use crate::flv::{Packet, PacketKind, milliseconds, sound_description};
use crate::rtmp::{MessageKind, Publisher};

/// How long the platform may take nothing, or not accept the stream, before the connection is given up.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long the goodbye may take.
const GOODBYE: Duration = Duration::from_secs(1);
/// How long to wait when there is nothing to do: under the time of a picture.
const PAUSE: Duration = Duration::from_millis(5);
/// Reads in a row before sending again: a server that never stops talking must not hold us.
const READS_IN_A_ROW: usize = 16;
const READ_BYTES: usize = 4096;

/// Sends the stream until it is asked to end (`Ok`) or the connection fails.
pub fn run(target: &Target, shared: &Shared) -> Result<(), Problem> {
    let mut connection = Connection::open(&target.address, &target.trust)?;
    let publisher = Publisher::new(target.address.clone(), target.key.clone());
    let mut session = Session {
        publisher,
        details: &target.details,
        began_at_us: None,
        config: Vec::new(),
    };
    let result = session.follow(&mut connection, shared);
    shared.queue().close();
    if result.is_ok() {
        session.say_goodbye(&mut connection);
    }
    connection.close();
    result
}

struct Session<'a> {
    publisher: Publisher,
    details: &'a [u8],
    /// The time of the first keyframe sent, which is the platform's 0.
    began_at_us: Option<u64>,
    /// The last description of the pictures it got.
    config: Vec<u8>,
}

impl Session<'_> {
    fn follow(&mut self, connection: &mut Connection, shared: &Shared) -> Result<(), Problem> {
        let mut progress = Instant::now();
        let mut opened = false;
        while !shared.must_end() {
            self.listen(connection)?;
            if self.publisher.accepted() && !opened {
                opened = true;
                progress = Instant::now();
                shared.queue().open();
                shared.update(|status| status.state = SendingState::Accepted);
            }
            let sent = self.send(connection, shared)?;
            let idle = self.publisher.outgoing().is_empty() && connection.flush()?;
            if sent > 0 || (opened && idle) {
                progress = Instant::now();
            } else if progress.elapsed() > PATIENCE {
                return Err(Problem::Silent);
            }
            shared.wait(PAUSE, idle);
        }
        Ok(())
    }

    fn listen(&mut self, connection: &mut Connection) -> Result<(), Problem> {
        let mut buffer = [0; READ_BYTES];
        for _ in 0..READS_IN_A_ROW {
            let Some(length) = connection.read(&mut buffer)? else {
                break;
            };
            self.publisher
                .receive(buffer.get(..length).unwrap_or_default())?;
        }
        Ok(())
    }

    /// Sends all that can go at once: how many bytes went.
    fn send(&mut self, connection: &mut Connection, shared: &Shared) -> Result<u64, Problem> {
        let mut sent = 0;
        loop {
            if self.publisher.outgoing().is_empty() {
                let Some(packet) = shared.queue().pop() else {
                    break;
                };
                self.publish(&packet);
            }
            let Some(length) = connection.write(self.publisher.outgoing())? else {
                break;
            };
            self.publisher.sent(length);
            sent += u64::try_from(length).unwrap_or(0);
        }
        if sent > 0 {
            shared.update(|status| status.sent_bytes += sent);
        }
        Ok(sent)
    }

    fn publish(&mut self, packet: &Packet) {
        let began_at_us = *self.began_at_us.get_or_insert_with(|| {
            self.publisher
                .publish(MessageKind::Details, 0, self.details);
            self.publisher
                .publish(MessageKind::Sound, 0, &sound_description());
            packet.decoded_at_us
        });
        let since_ms = milliseconds(packet.decoded_at_us).saturating_sub(milliseconds(began_at_us));
        // Back to 0 after 49 days, as the protocol has it.
        let timestamp_ms = u32::try_from(since_ms & u64::from(u32::MAX)).unwrap_or(0);
        let kind = match &packet.kind {
            PacketKind::Sound => MessageKind::Sound,
            PacketKind::Picture => MessageKind::Picture,
            PacketKind::Keyframe(config) => {
                if self.config != **config {
                    self.config.clone_from(config);
                    self.publisher
                        .publish(MessageKind::Picture, timestamp_ms, config);
                }
                MessageKind::Picture
            }
        };
        self.publisher.publish(kind, timestamp_ms, &packet.body);
    }

    fn say_goodbye(&mut self, connection: &mut Connection) {
        self.publisher.end();
        let until = Instant::now() + GOODBYE;
        while !self.publisher.outgoing().is_empty() && Instant::now() < until {
            match connection.write(self.publisher.outgoing()) {
                Ok(Some(length)) => self.publisher.sent(length),
                Ok(None) => std::thread::sleep(PAUSE),
                Err(_) => return,
            }
        }
    }
}
