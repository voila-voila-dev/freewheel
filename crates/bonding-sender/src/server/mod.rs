//! Runs the senders ([`srtla::Sender`](crate::srtla::Sender),
//! [`freewheel::Sender`](crate::freewheel::Sender)) on real UDP sockets, with one thread.

mod arguments;
mod event_loop;
mod file_mark;
mod freewheel_event_loop;
mod log_line;
mod random_bytes;
mod recording_folder;
mod recording_identity;
mod recording_queue;
mod serve_error;
mod source_list;
mod udp_io;

pub use arguments::{ArgumentError, SenderConfig};
pub use event_loop::{WAKE_INTERVAL, serve};
pub use file_mark::FileMark;
pub use freewheel_event_loop::{
    CAPACITY_REPORT_PERIOD, CapacityOutput, FREEWHEEL_WAKE_INTERVAL, random_session_id,
    serve_freewheel,
};
pub use log_line::log_line;
pub use recording_folder::{FOLDER_PERIOD, RecordingFolder};
pub use recording_queue::{ASIDE_FOR, ListedRecording, QueuedRecording, RecordingQueue};
pub use serve_error::ServeError;
pub use source_list::{parse_source_list, read_source_list};
pub use udp_io::{SEND_BUFFER_BYTES, UdpIo};
