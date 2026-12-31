//! What people and programs ask of the studio.

use super::cue_queue::AskedCue;
use super::output_state::{OutputState, SceneChoice};
use super::{Details, OnAir, Refusal, Studio};
use crate::Id;
use crate::scene::MediaFile;
use crate::show::{Change, CueSound, EventKind, MOST_NUMBER, Value};

impl Studio {
    /// The scene people chose for an output, which comes back after a cue, or with the cameras; `None`
    /// for an output that shows another's.
    #[must_use]
    pub fn chosen(&self, output: &Id) -> Option<&Id> {
        self.output(output).and_then(OutputState::chosen)
    }

    /// Whether an output is private, by itself.
    #[must_use]
    pub fn is_private(&self, output: &Id) -> bool {
        self.output(output).is_some_and(|output| output.private)
    }

    /// Whether a person holds an output's scene.
    #[must_use]
    pub fn is_locked(&self, output: &Id) -> bool {
        self.output(output).is_some_and(|output| output.locked)
    }

    /// Whether an output is muted.
    #[must_use]
    pub fn is_muted(&self, output: &Id) -> bool {
        self.output(output).is_some_and(|output| output.muted)
    }

    /// What a value holds, whatever a cue says of it for a while.
    #[must_use]
    pub fn value(&self, id: &Id) -> Option<&Value> {
        let (index, _) = self.slot(id)?;
        self.values.get(index)
    }

    /// Somebody chooses an output's scene, at once: the cue under way there ends. While a camera it
    /// needs is away, it waits for its return; while the output is private, for somebody to leave that.
    /// Choosing the private scene makes the output private.
    ///
    /// # Errors
    /// [`Refusal`]; nothing changes then.
    pub fn choose(&mut self, output: &Id, scene: &Id) -> Result<(), Refusal> {
        let exists = self.show.scene(scene).is_some();
        let state = self.output_mut(output)?;
        let SceneChoice::Own {
            chosen, private, ..
        } = &mut state.scenes
        else {
            return Err(Refusal::ShowsAnother(output.clone()));
        };
        if !exists {
            return Err(Refusal::UnknownScene(scene.clone()));
        }
        if scene == private {
            state.private = true;
        } else {
            *chosen = scene.clone();
        }
        state.cues.end();
        Ok(())
    }

    /// Somebody holds an output's chosen scene, or lets it go. Held, the cue under way there ends and the
    /// others wait.
    ///
    /// # Errors
    /// [`Refusal`]; nothing changes then.
    pub fn lock(&mut self, output: &Id, locked: bool) -> Result<(), Refusal> {
        let state = self.output_mut(output)?;
        if matches!(state.scenes, SceneChoice::SameAs(_)) {
            return Err(Refusal::ShowsAnother(output.clone()));
        }
        state.locked = locked;
        if locked {
            state.cues.end();
        }
        Ok(())
    }

    /// Somebody makes an output private, or every one with `None`; or leaves it. The cue under way there
    /// ends and the others wait.
    ///
    /// # Errors
    /// [`Refusal::UnknownOutput`]
    pub fn hide(&mut self, output: Option<&Id>, private: bool) -> Result<(), Refusal> {
        let hide = |state: &mut OutputState| {
            state.private = private;
            if private {
                state.cues.end();
            }
        };
        match output {
            Some(output) => hide(self.output_mut(output)?),
            None => self.outputs.iter_mut().for_each(hide),
        }
        Ok(())
    }

    /// Somebody mutes an output, or every one with `None`; or gives the sound back.
    ///
    /// # Errors
    /// [`Refusal::UnknownOutput`]
    pub fn mute(&mut self, output: Option<&Id>, muted: bool) -> Result<(), Refusal> {
        match output {
            Some(output) => self.output_mut(output)?.muted = muted,
            None => self
                .outputs
                .iter_mut()
                .for_each(|state| state.muted = muted),
        }
        Ok(())
    }

    /// Gives a value something else to hold.
    ///
    /// # Errors
    /// [`Refusal`]; nothing changes then.
    pub fn set_value(&mut self, id: &Id, value: Value) -> Result<(), Refusal> {
        let index = self.check_value(id, &value)?;
        if let Some(held) = self.values.get_mut(index) {
            *held = value;
        }
        Ok(())
    }

    /// Something happened. The values its cues change do so now, live or not; their scenes and sounds
    /// come on each output in their turn, during a live only.
    ///
    /// # Errors
    /// [`Refusal`]; nothing changes then.
    pub fn event(&mut self, id: &Id, said: &[(Id, Value)], now_us: u64) -> Result<(), Refusal> {
        let event = self
            .show
            .events()
            .iter()
            .find(|event| event.id == *id)
            .ok_or_else(|| Refusal::UnknownEvent(id.clone()))?;
        let details = Details::new(self.look_up(event, said)?);
        let cues: Vec<_> = self
            .show
            .cues()
            .iter()
            .filter(|cue| cue.event == *id)
            .cloned()
            .collect();
        for cue in cues {
            for change in &cue.changes {
                self.change(change, &details);
            }
            if self.on_air != OnAir::Live {
                continue;
            }
            let number = self.next_cue;
            self.next_cue += 1;
            for view in cue.views {
                let sound = view
                    .sound
                    .and_then(|sound| self.sound_file(&sound, &details));
                if let Ok(output) = self.output_mut(&view.output) {
                    output.cues.ask(AskedCue {
                        number,
                        priority: cue.priority,
                        asked_us: now_us,
                        lasts_us: cue.lasts_us,
                        too_late_us: cue.too_late_us,
                        scene: view.scene,
                        sound,
                        details: details.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn output(&self, id: &Id) -> Option<&OutputState> {
        let known = self.show.outputs().iter().position(|one| one.id == *id);
        known.and_then(|index| self.outputs.get(index))
    }

    fn output_mut(&mut self, id: &Id) -> Result<&mut OutputState, Refusal> {
        let known = self.show.outputs().iter().position(|one| one.id == *id);
        known
            .and_then(|index| self.outputs.get_mut(index))
            .ok_or_else(|| Refusal::UnknownOutput(id.clone()))
    }

    fn check_value(&self, id: &Id, value: &Value) -> Result<usize, Refusal> {
        let (index, slot) = self
            .slot(id)
            .ok_or_else(|| Refusal::UnknownValue(id.clone()))?;
        if slot.start.kind() == value.kind() && value.is_valid() {
            Ok(index)
        } else {
            Err(Refusal::WrongValue(id.clone()))
        }
    }

    /// What an event says, and what its lists add to it.
    fn look_up(
        &self,
        event: &EventKind,
        said: &[(Id, Value)],
    ) -> Result<Vec<(Id, Value)>, Refusal> {
        for (index, (id, _)) in said.iter().enumerate() {
            let expected = event.details.iter().any(|detail| detail.value == *id);
            if !expected || said.iter().take(index).any(|(before, _)| before == id) {
                return Err(Refusal::UnexpectedDetail(id.clone()));
            }
        }
        let mut found = said.to_vec();
        for detail in &event.details {
            let Some((id, value)) = said.iter().find(|(id, _)| *id == detail.value) else {
                return Err(Refusal::MissingDetail(detail.value.clone()));
            };
            self.check_value(id, value)?;
            let list = detail
                .list
                .as_ref()
                .and_then(|id| self.show.lists().iter().find(|list| list.id == *id));
            if let (Some(list), Value::Text(name)) = (list, value) {
                let entry = list
                    .entries
                    .iter()
                    .find(|entry| entry.id.as_str() == &**name)
                    .ok_or_else(|| Refusal::UnknownEntry {
                        list: list.id.clone(),
                        entry: name.to_string(),
                    })?;
                found.extend(entry.values.iter().cloned());
            }
        }
        Ok(found)
    }

    fn change(&mut self, change: &Change, details: &Details) {
        let (Change::Add { value: id, .. }
        | Change::Set { value: id, .. }
        | Change::Keep { value: id }) = change;
        let Some(held) = self
            .slot(id)
            .map(|(index, _)| index)
            .and_then(|index| self.values.get_mut(index))
        else {
            return;
        };
        match change {
            Change::Add { number, .. } => {
                if let Value::Number(held) = held {
                    *held = (*held + number).clamp(-MOST_NUMBER, MOST_NUMBER);
                }
            }
            Change::Set { to, .. } => *held = to.clone(),
            Change::Keep { .. } => {
                if let Some(said) = details.get(id) {
                    *held = said.clone();
                }
            }
        }
    }

    fn sound_file(&self, sound: &CueSound, details: &Details) -> Option<(MediaFile, f64)> {
        let named = sound.value.as_ref().and_then(|id| {
            let value = details.get(id).or_else(|| self.value(id));
            match value {
                Some(Value::File(file)) => file.clone(),
                _ => None,
            }
        });
        let file = named.or_else(|| sound.file.clone())?;
        Some((file, sound.volume))
    }
}
