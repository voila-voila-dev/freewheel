//! The videos of a show, each played again from its start when it ends.

mod playing_video;
mod video_file;
mod videos;

pub use video_file::{LONGEST_VIDEO_SECONDS, VideoFile};
pub use videos::Videos;
