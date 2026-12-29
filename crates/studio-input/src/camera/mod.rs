//! A camera, from its SRT stream to what it plays.

mod camera_input;
mod decoding_thread;
mod player_output;
mod stream_reader;

pub use camera_input::CameraInput;
pub use decoding_thread::DecodingThread;
pub use stream_reader::{StreamOutput, StreamReader};
