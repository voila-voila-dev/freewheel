//! Small pictures of the cameras and of what is on air.

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use studio::show::Show;
use studio_composition::Picture;
use studio_encoding::{Encoded, EncodingSettings};

use super::hub::Hub;
use super::{Control, Frame};
use crate::engine::EngineOutput;

/// Four a second: enough to see what happens, about 0.5 Mbit/s each.
pub const PREVIEW_EVERY: Duration = Duration::from_millis(250);
/// The widest preview, in pixels.
const WIDEST: usize = 480;
/// JPEG's, from 1 to 100.
const QUALITY: u8 = 60;
/// Pictures that wait to be compressed: those of one round.
const MOST_WAITING: usize = 16;

/// Makes previews while somebody looks at them. The studio's loop only shrinks pictures; a thread
/// compresses them.
#[derive(Debug)]
pub struct Previews {
    hub: Arc<Hub>,
    outputs: Vec<String>,
    cameras: Vec<String>,
    pictures: SyncSender<(String, Picture)>,
    next_us: u64,
    is_due: bool,
}

impl Previews {
    /// For everybody `control` tells.
    ///
    /// # Errors
    /// The system gives no thread.
    pub fn start(control: &Control, show: &Show) -> io::Result<Self> {
        let hub = Arc::clone(control.hub());
        let (pictures, asked) = sync_channel::<(String, Picture)>(MOST_WAITING);
        thread::Builder::new().name("previews".to_owned()).spawn({
            let hub = Arc::clone(&hub);
            move || {
                for (name, picture) in asked {
                    if let Ok(jpeg) = picture.to_jpeg(QUALITY) {
                        hub.tell(&Frame::preview(&name, &jpeg));
                    }
                }
            }
        })?;
        let outputs = show.outputs().iter();
        let cameras = show.cameras().iter();
        Ok(Self {
            hub,
            outputs: outputs.map(|one| format!("outputs/{}", one.id)).collect(),
            cameras: cameras.map(|one| format!("cameras/{}", one.id)).collect(),
            pictures,
            next_us: 0,
            is_due: false,
        })
    }

    /// Before the moments due at `now_us` are made: whether their pictures are wanted.
    pub fn prepare(&mut self, now_us: u64) -> bool {
        self.is_due = now_us >= self.next_us && self.hub.is_watched();
        if self.is_due {
            let every_us = u64::try_from(PREVIEW_EVERY.as_micros()).unwrap_or(u64::MAX);
            self.next_us = now_us.saturating_add(every_us);
        }
        self.is_due
    }

    /// The picture of the camera at this place in the show.
    pub fn camera(&self, camera: usize, picture: &Picture) {
        self.take(self.cameras.get(camera), picture);
    }

    fn output(&self, output: usize, picture: &Picture) {
        self.take(self.outputs.get(output), picture);
    }

    fn take(&self, name: Option<&String>, picture: &Picture) {
        if let (true, Some(name)) = (self.is_due, name) {
            let mut small = Picture::default();
            picture.shrink_into(picture.width().div_ceil(WIDEST), &mut small);
            // The machine is busy: the next one will do.
            let _ = self.pictures.try_send((name.clone(), small));
        }
    }
}

/// Where what the engine makes goes, looked at on its way.
#[derive(Debug)]
pub struct Watched<'a, O> {
    /// Where it goes.
    pub output: &'a mut O,
    /// Who looks; `None` without a control socket.
    pub previews: Option<&'a Previews>,
}

impl<O: EngineOutput> EngineOutput for Watched<'_, O> {
    fn began(&mut self, output: usize, encoding: &EncodingSettings) -> io::Result<()> {
        self.output.began(output, encoding)
    }

    fn made(&mut self, output: usize, picture: &Picture) {
        if let Some(previews) = self.previews {
            previews.output(output, picture);
        }
        self.output.made(output, picture);
    }

    fn encoded(&mut self, output: usize, encoded: &Encoded<'_>) {
        self.output.encoded(output, encoded);
    }

    fn ended(&mut self) {
        self.output.ended();
    }
}
