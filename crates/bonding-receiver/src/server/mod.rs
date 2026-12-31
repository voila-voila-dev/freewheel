//! Runs the receivers ([`srtla::Receiver`](crate::srtla::Receiver),
//! [`freewheel::Receiver`](crate::freewheel::Receiver)) on real UDP sockets, with one thread.

mod arguments;
mod event_loop;
mod file_disk;
mod free_bytes;
mod freewheel_event_loop;
mod log_line;
mod recording_writer;
mod safe_file;
mod udp_io;

pub use arguments::{ArgumentError, ServerConfig};
pub use event_loop::{WAKE_INTERVAL, serve};
pub use file_disk::{
    FileDisk, LEAVING_EXTENSION, MOVED_EXTENSION, PARTIAL_EXTENSION, PLAINTEXT_DIRECTORY,
    WHOLE_EXTENSION,
};
pub use free_bytes::free_bytes;
pub use freewheel_event_loop::{FREEWHEEL_WAKE_INTERVAL, serve_freewheel};
pub use log_line::log_line;
pub use recording_writer::{LEAVING_PERIOD, RecordingWriter, SYNC_PERIOD};
pub use safe_file::{remove_if_there, replace_file, sync_directory};
pub use udp_io::UdpIo;
