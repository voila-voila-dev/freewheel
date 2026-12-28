//! Every platform an output goes to.

use std::sync::Arc;

use studio_encoding::Encoded;

use super::Destination;
use crate::flv::PacketMaker;

/// Every platform an output goes to: encoded once, sent to all.
#[derive(Debug, Default)]
pub struct Platforms {
    maker: PacketMaker,
    destinations: Vec<Destination>,
}

impl Platforms {
    /// Adds one, at any time: it begins at the next keyframe.
    pub fn add(&mut self, destination: Destination) {
        self.destinations.push(destination);
    }

    /// Those there are, in the order they were added.
    #[must_use]
    pub fn destinations(&self) -> &[Destination] {
        &self.destinations
    }

    /// Gives a picture or a sound to all of them, without waiting for any.
    pub fn send(&mut self, encoded: &Encoded) {
        let packet = Arc::new(self.maker.make(encoded));
        for destination in &self.destinations {
            destination.give(&packet);
        }
    }

    /// Ends the stream everywhere.
    pub fn end(self) {
        for destination in &self.destinations {
            destination.ask_to_end();
        }
        for destination in self.destinations {
            destination.end();
        }
    }
}
