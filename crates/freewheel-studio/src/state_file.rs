//! What survives a crash or a reboot, on disk.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::SystemTime;

use studio::programme::SavedState;

use crate::engine::Earlier;

/// Keeps the state of the live in a file, written by a thread of its own: a slow disk never delays a
/// picture, a full one costs only what a crash would lose.
#[derive(Debug)]
pub struct StateFile {
    states: SyncSender<SavedState>,
}

impl StateFile {
    /// What was kept in `path`, and for how long; `None` when there is nothing.
    ///
    /// # Errors
    /// The file cannot be read, or is damaged.
    pub fn read(path: &Path) -> io::Result<Option<Earlier>> {
        let text = match fs::read_to_string(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            text => text?,
        };
        let state = SavedState::parse(&text)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        // A clock set back since then says nothing: as if it had just happened.
        let down = SystemTime::now()
            .duration_since(fs::metadata(path)?.modified()?)
            .unwrap_or_default();
        Ok(Some(Earlier {
            state,
            down_us: u64::try_from(down.as_micros()).unwrap_or(u64::MAX),
        }))
    }

    /// Keeps states in `path` from now on. `on_problem` is told when one cannot be written, once until
    /// one can.
    ///
    /// # Errors
    /// The system gives no thread.
    pub fn start(
        path: PathBuf,
        on_problem: impl Fn(&io::Error) + Send + 'static,
    ) -> io::Result<Self> {
        let (states, asked) = sync_channel(1);
        thread::Builder::new()
            .name("state".to_owned())
            .spawn(move || keep_writing(&path, &asked, &on_problem))?;
        Ok(Self { states })
    }

    /// Keeps this one, unless the disk is still busy with another: `false` then.
    #[must_use]
    pub fn keep(&self, state: SavedState) -> bool {
        self.states.try_send(state).is_ok()
    }
}

fn keep_writing(path: &Path, asked: &Receiver<SavedState>, on_problem: &dyn Fn(&io::Error)) {
    let mut is_told = false;
    for state in asked {
        match write(path, &state.to_text()) {
            Ok(()) => is_told = false,
            Err(error) => {
                if !is_told {
                    on_problem(&error);
                }
                is_told = true;
            }
        }
    }
}

/// The file always holds one whole state, the former or the new one, even after a power cut.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let next = path.with_extension("next");
    let mut file = File::create(&next)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&next, path)
}
