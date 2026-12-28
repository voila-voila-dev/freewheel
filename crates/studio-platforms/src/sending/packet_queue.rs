//! What waits to be sent to one platform.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::flv::{Packet, PacketKind};

/// What waits to be sent to one platform. It never holds more than a few seconds: when the platform is
/// too slow, pictures are given up until the next keyframe, and the sound goes on.
#[derive(Debug)]
pub struct PacketQueue {
    longest_us: u64,
    waiting: VecDeque<Arc<Packet>>,
    /// Pictures are of no use before the next keyframe.
    needs_keyframe: bool,
    /// Closed, it takes nothing.
    stage: Stage,
    lost_pictures: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Closed,
    /// Open, and nothing taken yet: a stream begins with a keyframe.
    Beginning,
    Flowing,
}

impl PacketQueue {
    /// Holds at most `longest_us` microseconds of stream.
    #[must_use]
    pub const fn new(longest_us: u64) -> Self {
        Self {
            longest_us,
            waiting: VecDeque::new(),
            needs_keyframe: true,
            stage: Stage::Closed,
            lost_pictures: 0,
        }
    }

    /// Begins to take packets, from the next keyframe on.
    pub const fn open(&mut self) {
        self.stage = Stage::Beginning;
        self.needs_keyframe = true;
    }

    /// Forgets what waits, and takes nothing more until opened again.
    pub fn close(&mut self) {
        self.stage = Stage::Closed;
        self.waiting.clear();
    }

    /// Takes a packet, or leaves it out.
    pub fn push(&mut self, packet: &Arc<Packet>) {
        if self.stage == Stage::Closed {
            return;
        }
        match packet.kind {
            PacketKind::Keyframe(_) => {
                self.stage = Stage::Flowing;
                self.needs_keyframe = false;
            }
            PacketKind::Picture if self.needs_keyframe => {
                if self.stage == Stage::Flowing {
                    self.lost_pictures += 1;
                }
                return;
            }
            PacketKind::Sound if self.stage == Stage::Beginning => return,
            PacketKind::Picture | PacketKind::Sound => {}
        }
        self.waiting.push_back(Arc::clone(packet));
        if self.is_too_long() {
            self.give_up_pictures();
        }
    }

    /// The oldest packet.
    pub fn pop(&mut self) -> Option<Arc<Packet>> {
        self.waiting.pop_front()
    }

    /// Something waits.
    #[must_use]
    pub fn has_some(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Pictures left out because the platform was too slow.
    #[must_use]
    pub const fn lost_pictures(&self) -> u64 {
        self.lost_pictures
    }

    fn is_too_long(&self) -> bool {
        let times = self.waiting.front().zip(self.waiting.back());
        times.is_some_and(|(first, last)| {
            last.decoded_at_us.saturating_sub(first.decoded_at_us) > self.longest_us
        })
    }

    fn give_up_pictures(&mut self) {
        let before = self.waiting.len();
        self.waiting
            .retain(|packet| packet.kind == PacketKind::Sound);
        let given_up = before - self.waiting.len();
        self.lost_pictures += u64::try_from(given_up).unwrap_or(0);
        self.needs_keyframe = true;
        // Not even the sound goes through: the oldest is given up too.
        while self.is_too_long() {
            self.waiting.pop_front();
        }
    }
}
