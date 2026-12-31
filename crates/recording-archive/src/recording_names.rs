//! The recordings' real names, as the boxes say them.

use std::fs;
use std::path::PathBuf;

use bonding_protocol::freewheel::RecordingId;
use bonding_sender::server::UploadStatus;

/// Where the boxes' last status is kept: `<directory>/<box public key>.json`, each one the
/// `FREEWHEEL_UPLOAD_STATUS` of that box, as it wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingNames {
    directory: Option<PathBuf>,
}

impl RecordingNames {
    /// The names in `directory`; without one, none is known.
    #[must_use]
    pub const fn new(directory: Option<PathBuf>) -> Self {
        Self { directory }
    }

    /// What the box `owner` calls its recording `id`; `None` if it did not say.
    #[must_use]
    pub fn get(&self, owner: &str, id: RecordingId) -> Option<String> {
        let path = self.directory.as_ref()?.join(format!("{owner}.json"));
        let status = UploadStatus::decode(&fs::read_to_string(path).ok()?)?;
        status
            .recordings
            .into_iter()
            .find(|recording| recording.id == Some(id))
            .map(|recording| recording.name)
    }
}
