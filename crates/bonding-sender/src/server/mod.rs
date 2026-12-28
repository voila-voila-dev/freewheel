//! Runs the senders ([`srtla::Sender`](crate::srtla::Sender),
//! [`freewheel::Sender`](crate::freewheel::Sender)) on real UDP sockets, with one thread.

mod arguments;
mod event_loop;
mod file_mark;
mod freewheel_event_loop;
mod json;
mod log_line;
mod random_bytes;
mod recording_folder;
mod recording_identity;
mod recording_queue;
mod serve_error;
mod server_lookup;
mod source_list;
mod source_list_watcher;
mod status_file;
mod udp_io;
mod upload_rate;
mod upload_status;

pub use arguments::{ArgumentError, SenderArguments, SenderConfig, ServerName};
pub use event_loop::{WAKE_INTERVAL, serve};
pub use file_mark::FileMark;
pub use freewheel_event_loop::{
    CAPACITY_REPORT_PERIOD, CapacityOutput, FREEWHEEL_WAKE_INTERVAL, SERVER_SILENCE, Surroundings,
    random_session_id, serve_freewheel,
};
pub use log_line::log_line;
pub use recording_folder::{FOLDER_PERIOD, RecordingFolder};
pub use recording_queue::{ASIDE_FOR, ListedRecording, QueuedRecording, RecordingQueue};
pub use serve_error::ServeError;
pub use server_lookup::{FIRST_RETRY, LONGEST_RETRY, ServerLookup, next_address};
pub use source_list::{parse_source_list, read_source_list};
pub use source_list_watcher::{SOURCE_LIST_PERIOD, SourceListChanges, SourceListWatcher};
pub use status_file::{STATUS_PERIOD, UPLOAD_STATUS_VARIABLE};
pub use udp_io::{SEND_BUFFER_BYTES, UdpIo};
pub use upload_rate::{RATE_WINDOW, UploadRate};
pub use upload_status::{Connection, RecordingProgress, UploadStage, UploadStatus};
