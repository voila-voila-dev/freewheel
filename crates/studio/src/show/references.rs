//! How the parts of a show name one another.

use super::{ValueKind, ValueSlot};
use crate::Id;
use crate::json::JsonError;

/// Refuses an identifier used twice in the list at `place`, whose elements hold it in `field`.
pub(super) fn unique<'a>(
    ids: impl IntoIterator<Item = &'a Id>,
    place: &str,
    field: &str,
) -> Result<(), JsonError> {
    let mut seen: Vec<&Id> = Vec::new();
    for (index, id) in ids.into_iter().enumerate() {
        if seen.contains(&id) {
            return Err(JsonError::new(
                format!("{place}[{index}].{field}"),
                format!("{id} is used twice"),
            ));
        }
        seen.push(id);
    }
    Ok(())
}

/// Refuses the name of a thing the show does not have.
pub(super) fn known<'a>(
    mut ids: impl Iterator<Item = &'a Id>,
    id: &Id,
    what: &str,
    place: &str,
) -> Result<(), JsonError> {
    if ids.any(|known| known == id) {
        Ok(())
    } else {
        Err(JsonError::new(place, format!("there is no {what} {id}")))
    }
}

/// What the value `id` holds.
pub(super) fn kind_of(slots: &[ValueSlot], id: &Id, place: &str) -> Result<ValueKind, JsonError> {
    known(slots.iter().map(|slot| &slot.id), id, "value", place)?;
    Ok(slots
        .iter()
        .find(|slot| slot.id == *id)
        .map_or(ValueKind::Text, |slot| slot.start.kind()))
}

/// Refuses a value that does not hold a `wanted`.
pub(super) fn must_hold(
    slots: &[ValueSlot],
    id: &Id,
    wanted: ValueKind,
    place: &str,
) -> Result<(), JsonError> {
    if kind_of(slots, id, place)? == wanted {
        return Ok(());
    }
    let problem = match wanted {
        ValueKind::Text => "must be a value that holds a text",
        ValueKind::Number => "must be a value that holds a number",
        ValueKind::File => "must be a value that holds a file",
    };
    Err(JsonError::new(place, problem))
}
