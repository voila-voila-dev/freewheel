//! Decoding, where nothing it does can harm the rest.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use studio_composition::Picture;

use super::{StreamOutput, StreamReader};
use crate::decoding::DecodedSound;
use crate::mpeg_ts::Timestamp;
use crate::srt::SrtEvent;

/// What may wait to be decoded: over three seconds at 12 Mbit/s.
const MOST_WAITING: usize = 4096;
/// Decoding that takes nothing for this long never will.
const STUCK_AFTER: Duration = Duration::from_secs(5);

/// An [`SrtEvent`] on its way to the other thread.
enum Message {
    Arrived,
    Bytes(Vec<u8>),
    Lost,
    Left,
}

/// What could not be said for want of room, the worst last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Unsaid {
    Nothing,
    Lost,
    Arrived,
}

/// Makes where a thread puts what it decodes.
type MakeOutput = dyn Fn() -> Box<dyn StreamOutput + Send> + Send;

/// The thread that decodes a camera's stream. It never makes the one that receives wait, and is
/// replaced if it gets stuck.
pub struct DecodingThread {
    make_output: Box<MakeOutput>,
    messages: SyncSender<Message>,
    /// Nobody listens to that thread any more.
    is_abandoned: Arc<AtomicBool>,
    unsaid: Unsaid,
    full_since: Option<Instant>,
}

impl DecodingThread {
    /// Starts it. `make_output` is called again for each thread that takes over from another.
    ///
    /// # Errors
    /// When the system gives no thread.
    pub fn start(
        make_output: impl Fn() -> Box<dyn StreamOutput + Send> + Send + 'static,
    ) -> io::Result<Self> {
        let (messages, is_abandoned) = spawn(make_output())?;
        Ok(Self {
            make_output: Box::new(make_output),
            messages,
            is_abandoned,
            unsaid: Unsaid::Nothing,
            full_since: None,
        })
    }

    /// Passes what the listener heard. What does not fit is lost, as on a bad network.
    pub fn receive(&mut self, now: Instant, event: SrtEvent<'_>) {
        let first = match self.unsaid {
            Unsaid::Nothing => None,
            Unsaid::Lost => Some(Message::Lost),
            Unsaid::Arrived => Some(Message::Arrived),
        };
        if let Some(first) = first
            && !self.pass(now, first)
        {
            self.keep_unsaid(event);
            return;
        }
        self.unsaid = Unsaid::Nothing;
        let message = match event {
            SrtEvent::Arrived => Message::Arrived,
            SrtEvent::Bytes(bytes) => Message::Bytes(bytes.to_vec()),
            SrtEvent::Lost => Message::Lost,
            SrtEvent::Left => Message::Left,
        };
        if !self.pass(now, message) {
            self.keep_unsaid(event);
        }
    }

    fn keep_unsaid(&mut self, event: SrtEvent<'_>) {
        let unsaid = if event == SrtEvent::Arrived {
            Unsaid::Arrived
        } else {
            Unsaid::Lost
        };
        self.unsaid = self.unsaid.max(unsaid);
    }

    fn pass(&mut self, now: Instant, message: Message) -> bool {
        let is_gone = match self.messages.try_send(message) {
            Ok(()) => {
                self.full_since = None;
                return true;
            }
            Err(TrySendError::Full(_)) => {
                let since = *self.full_since.get_or_insert(now);
                now.saturating_duration_since(since) >= STUCK_AFTER
            }
            Err(TrySendError::Disconnected(_)) => true,
        };
        if is_gone {
            self.replace();
        }
        false
    }

    /// Another thread takes over, from the next keyframe. The one that is stuck cannot be stopped: it
    /// is left where it is, and has no say any more.
    fn replace(&mut self) {
        self.is_abandoned.store(true, Ordering::Relaxed);
        // Without a thread now, there may be one at the next message.
        if let Ok((messages, is_abandoned)) = spawn((self.make_output)()) {
            self.messages = messages;
            self.is_abandoned = is_abandoned;
            self.unsaid = Unsaid::Arrived;
            self.full_since = None;
        }
    }
}

fn spawn(
    output: Box<dyn StreamOutput + Send>,
) -> io::Result<(SyncSender<Message>, Arc<AtomicBool>)> {
    let (messages, received) = sync_channel(MOST_WAITING);
    let is_abandoned = Arc::new(AtomicBool::new(false));
    let mut output = HeededOutput {
        output,
        is_abandoned: Arc::clone(&is_abandoned),
    };
    thread::Builder::new()
        .name("camera-decoding".to_owned())
        .spawn(move || decode(&received, &mut output))?;
    Ok((messages, is_abandoned))
}

fn decode(messages: &Receiver<Message>, output: &mut HeededOutput) {
    let mut reader = StreamReader::new();
    while let Ok(message) = messages.recv() {
        let event = match &message {
            Message::Arrived => SrtEvent::Arrived,
            Message::Bytes(bytes) => SrtEvent::Bytes(bytes),
            Message::Lost => SrtEvent::Lost,
            Message::Left => SrtEvent::Left,
        };
        let done = catch_unwind(AssertUnwindSafe(|| reader.receive(event, output)));
        if done.is_err() {
            // Whatever it was doing is dropped; it starts again at the next keyframe.
            reader = StreamReader::new();
        }
    }
}

/// An output that hears nothing from a thread that was replaced, should it wake up.
struct HeededOutput {
    output: Box<dyn StreamOutput + Send>,
    is_abandoned: Arc<AtomicBool>,
}

impl HeededOutput {
    fn heeded(&mut self) -> Option<&mut (dyn StreamOutput + Send)> {
        let is_heeded = !self.is_abandoned.load(Ordering::Relaxed);
        is_heeded.then_some(self.output.as_mut())
    }
}

impl StreamOutput for HeededOutput {
    fn restart(&mut self) {
        if let Some(output) = self.heeded() {
            output.restart();
        }
    }

    fn picture(&mut self, stamp: Timestamp, picture: &mut Picture) {
        if let Some(output) = self.heeded() {
            output.picture(stamp, picture);
        }
    }

    fn sound(&mut self, stamp: Timestamp, sound: &DecodedSound<'_>) {
        if let Some(output) = self.heeded() {
            output.sound(stamp, sound);
        }
    }
}
