//! The recordings the boxes upload, as the server keeps them (M1b step 9): a copy per recording,
//! and a map of what of it is safe on disk (`docs/technical/protocol/freewheel.md`, "Recording
//! upload").
//!
//! A copy the archive has can leave the disk (M2 step 7): a marker with its length stays, so that the box is
//! still told the server has it whole.
//!
//! [`RecordingStore`] decides what is safe, on any [`RecordingDisk`]; the server runs it on files, on a
//! thread of its own ([`RecordingWriter`](crate::server::RecordingWriter)).

mod checksum;
mod held_ranges;
mod memory_disk;
mod recording_disk;
mod recording_key;
mod recording_length;
mod recording_map;
mod recording_store;
mod stored_recording;

pub use held_ranges::HeldRanges;
pub use memory_disk::MemoryDisk;
pub use recording_disk::{LoadedCopy, RecordingDisk};
pub use recording_key::RecordingKey;
pub use recording_length::{decode_length, encode_length};
pub use recording_map::{decode_map, encode_map};
pub use recording_store::{FORGET_IDLE_US, RecordingStore};
pub use stored_recording::StoredRecording;
