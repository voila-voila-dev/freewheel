//! What an event says, for the scene its cue shows.

use std::sync::Arc;

use crate::Id;
use crate::show::Value;

/// Values that replace the show's own, in one scene of one cue: two cues in a row, or one leaving while
/// the next comes, each keep theirs. Copying them allocates nothing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Details(Option<Arc<[(Id, Value)]>>);

impl Details {
    pub(super) fn new(values: Vec<(Id, Value)>) -> Self {
        Self((!values.is_empty()).then(|| values.into()))
    }

    /// What replaces the value `id`, if something does.
    #[must_use]
    pub fn get(&self, id: &Id) -> Option<&Value> {
        self.0
            .iter()
            .flat_map(|values| values.iter())
            .find(|(known, _)| known == id)
            .map(|(_, value)| value)
    }
}
