//! Why the studio did not do what it was asked.

use core::fmt;

use crate::Id;

/// Why the studio did not do what it was asked. Nothing changed then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// No camera has this way in.
    UnknownInput(Id),
    /// The show has no such output.
    UnknownOutput(Id),
    /// The show has no such scene.
    UnknownScene(Id),
    /// The show has no such value.
    UnknownValue(Id),
    /// The show has no such event.
    UnknownEvent(Id),
    /// The output shows the scenes of another: that one is to be asked.
    ShowsAnother(Id),
    /// The value holds something else: a text, a number or a file; or this one is too long or too large.
    WrongValue(Id),
    /// The event must say this, and did not.
    MissingDetail(Id),
    /// The event does not have this to say, or it was said twice.
    UnexpectedDetail(Id),
    /// The list has no such entry.
    UnknownEntry {
        /// The list.
        list: Id,
        /// What the event said.
        entry: String,
    },
    /// Pictures per second, outputs and their sizes stay the same during a live.
    LiveNeedsSameOutputs,
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownInput(id) => write!(out, "no camera has the input {id}"),
            Self::UnknownOutput(id) => write!(out, "there is no output {id}"),
            Self::UnknownScene(id) => write!(out, "there is no scene {id}"),
            Self::UnknownValue(id) => write!(out, "there is no value {id}"),
            Self::UnknownEvent(id) => write!(out, "there is no event {id}"),
            Self::ShowsAnother(id) => write!(out, "{id} shows the scenes of another output"),
            Self::WrongValue(id) => write!(out, "{id} cannot hold that"),
            Self::MissingDetail(id) => write!(out, "the event must say {id}"),
            Self::UnexpectedDetail(id) => write!(out, "the event has no {id} to say, or not twice"),
            Self::UnknownEntry { list, entry } => write!(out, "{list} has no entry \"{entry}\""),
            Self::LiveNeedsSameOutputs => out.write_str(
                "pictures per second, outputs and their sizes cannot change during a live",
            ),
        }
    }
}

impl core::error::Error for Refusal {}
