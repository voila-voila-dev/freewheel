//! Follows the source list as the box's modems come and go.

use std::io;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use super::source_list::read_source_list;

/// How often the list is read again.
pub const SOURCE_LIST_PERIOD: Duration = Duration::from_secs(1);

/// Decides when a list that was read again counts: once two reads in a row agree, since a read may
/// fall while the file is being written; at once when whoever wrote it says so, or for the first one
/// that names a link: the box must not wait to go live, and what is missing from it follows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceListChanges {
    known: Option<Vec<Ipv4Addr>>,
    seen: Option<Vec<Ipv4Addr>>,
}

impl SourceListChanges {
    /// The list just read, `announced` if its writer says it is whole: the new list, if it is one.
    pub fn on_read(&mut self, list: Vec<Ipv4Addr>, announced: bool) -> Option<Vec<Ipv4Addr>> {
        let first = self.known.is_none() && !list.is_empty();
        let agrees = announced || first || self.seen.as_ref() == Some(&list);
        self.seen = Some(list.clone());
        if !agrees || self.known.as_ref() == Some(&list) {
            return None;
        }
        self.known = Some(list.clone());
        Some(list)
    }
}

/// The source list, read again every [`SOURCE_LIST_PERIOD`] by a thread of its own. A list that is
/// missing or cannot be read changes nothing: it is said once and tried again.
#[derive(Debug)]
pub struct SourceListWatcher {
    lists: Receiver<Vec<Ipv4Addr>>,
    announcements: Sender<()>,
}

impl SourceListWatcher {
    /// Follows the list at `path`, which may not exist yet.
    ///
    /// # Errors
    /// The thread cannot start.
    pub fn start(path: PathBuf) -> io::Result<Self> {
        let (list, lists) = channel();
        let (announcements, announced) = channel();
        thread::Builder::new()
            .name("source-list".to_owned())
            .spawn(move || follow(&path, &list, &announced))?;
        Ok(Self {
            lists,
            announcements,
        })
    }

    /// The list was just written (`SIGHUP`): it is read at once.
    pub fn read_now(&self) {
        let _ = self.announcements.send(());
    }

    /// The new list, if it changed since the last call.
    #[must_use]
    pub fn changed(&self) -> Option<Vec<Ipv4Addr>> {
        self.lists.try_iter().last()
    }
}

/// The thread, until the watcher is dropped.
fn follow(path: &std::path::Path, lists: &Sender<Vec<Ipv4Addr>>, announcements: &Receiver<()>) {
    let mut changes = SourceListChanges::default();
    let mut announced = false;
    let mut failure_reported = false;
    loop {
        match read_source_list(path) {
            Ok(list) => {
                failure_reported = false;
                if let Some(list) = changes.on_read(list, announced)
                    && lists.send(list).is_err()
                {
                    return;
                }
            }
            Err(error) => {
                if !failure_reported {
                    eprintln!("cannot read {} yet: {error}", path.display());
                }
                failure_reported = true;
            }
        }
        announced = match announcements.recv_timeout(SOURCE_LIST_PERIOD) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}
