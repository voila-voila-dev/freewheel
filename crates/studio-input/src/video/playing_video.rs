//! A video on air.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread;

use studio_composition::Picture;

use super::VideoFile;

/// Pictures decoded ahead: a tenth of a second, for a machine that is busy a moment.
const AHEAD: usize = 4;

/// A video on air, decoded by a thread as it plays, again and again.
#[derive(Debug)]
pub(super) struct PlayingVideo {
    file: Arc<VideoFile>,
    ready: Receiver<Picture>,
    /// Pictures already shown, whose memory is used again.
    used: Sender<Picture>,
    shown: Option<Picture>,
    /// Pictures received.
    count: u64,
}

impl PlayingVideo {
    /// Starts it, its first picture ready at once.
    pub(super) fn start(file: Arc<VideoFile>) -> io::Result<Self> {
        let (sender, ready) = sync_channel(AHEAD);
        let (used, spare) = channel();
        thread::Builder::new().name("video".to_owned()).spawn({
            let file = Arc::clone(&file);
            move || while play_once(&file, &sender, &spare) {}
        })?;
        Ok(Self {
            file,
            ready,
            used,
            shown: None,
            count: 0,
        })
    }

    /// Goes to the picture due `position_us` after it began. Never waits: if decoding is late, the
    /// last picture stays, and those that are due by then are left out.
    pub(super) fn go_to(&mut self, position_us: u64) {
        let due = self.file.picture_at(position_us);
        while self.count <= due
            && let Ok(picture) = self.ready.try_recv()
        {
            self.count += 1;
            if let Some(before) = self.shown.replace(picture) {
                // Nobody uses them again once the thread has ended.
                let _ = self.used.send(before);
            }
        }
    }

    pub(super) fn shown(&self) -> &Picture {
        self.shown.as_ref().unwrap_or_else(|| self.file.first())
    }
}

/// Decodes it once and gives its pictures in order; `false` once nobody wants them any more.
fn play_once(file: &VideoFile, ready: &SyncSender<Picture>, spare: &Receiver<Picture>) -> bool {
    let mut early: BTreeMap<usize, Picture> = BTreeMap::new();
    let mut next = 0;
    let mut is_wanted = true;
    let decoded = file.decode(&mut |rank, picture| {
        let other = spare.try_recv().unwrap_or_default();
        early.insert(rank, core::mem::replace(picture, other));
        while is_wanted && let Some(picture) = early.remove(&next) {
            next += 1;
            is_wanted = ready.send(picture).is_ok();
        }
        is_wanted
    });
    // It was decoded whole when it was read: an error now would come back for ever.
    is_wanted && decoded.is_ok()
}
