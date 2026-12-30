//! Takes an object apart, field by field, and says what is missing, wrong or unknown.

use super::{Json, JsonError};

/// The fields of one object, not read yet. Each is taken once, by its name; [`finish`](Self::finish)
/// then refuses what nobody took. Every error says where in the file.
#[derive(Debug)]
pub struct Fields {
    path: String,
    fields: Vec<(String, Json)>,
}

/// The elements of an array, each with its path.
///
/// # Errors
/// It is not an array.
pub fn elements(value: Json, path: &str) -> Result<Vec<(String, Json)>, JsonError> {
    let Json::Array(values) = value else {
        return Err(JsonError::new(path, "must be a list"));
    };
    Ok(values
        .into_iter()
        .enumerate()
        .map(|(index, value)| (format!("{path}[{index}]"), value))
        .collect())
}

impl Fields {
    /// Those of `value`, found at `path` in the file.
    ///
    /// # Errors
    /// It is not an object.
    pub fn of(value: Json, path: impl Into<String>) -> Result<Self, JsonError> {
        let path = path.into();
        match value {
            Json::Object(fields) => Ok(Self { path, fields }),
            _ => Err(JsonError::new(path, "must be an object")),
        }
    }

    /// Where the field `name` is in the file.
    #[must_use]
    pub fn path(&self, name: &str) -> String {
        if self.path.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", self.path)
        }
    }

    /// What is wrong with the field `name`.
    #[must_use]
    pub fn error(&self, name: &str, problem: impl Into<String>) -> JsonError {
        JsonError::new(self.path(name), problem)
    }

    /// Takes a field that must be there.
    ///
    /// # Errors
    /// It is missing.
    pub fn take(&mut self, name: &str) -> Result<Json, JsonError> {
        self.fields
            .iter()
            .position(|(known, _)| known == name)
            .map(|at| self.fields.remove(at).1)
            .ok_or_else(|| self.error(name, "is missing"))
    }

    /// Whether a field is there and `null`.
    #[must_use]
    pub fn is_null(&self, name: &str) -> bool {
        self.fields
            .iter()
            .any(|(known, value)| known == name && *value == Json::Null)
    }

    /// An object.
    ///
    /// # Errors
    /// It is missing, or something else.
    pub fn object(&mut self, name: &str) -> Result<Self, JsonError> {
        Self::of(self.take(name)?, self.path(name))
    }

    /// The elements of an array, each with its path.
    ///
    /// # Errors
    /// It is missing, or something else.
    pub fn list(&mut self, name: &str) -> Result<Vec<(String, Json)>, JsonError> {
        elements(self.take(name)?, &self.path(name))
    }

    /// The object in a field, or `None` for `null`.
    ///
    /// # Errors
    /// It is missing, or something else.
    pub fn optional_object(&mut self, name: &str) -> Result<Option<Self>, JsonError> {
        match self.take(name)? {
            Json::Null => Ok(None),
            value => Self::of(value, self.path(name)).map(Some),
        }
    }

    /// Every field left, with its name, its path and its value: for an object whose names are data.
    #[must_use]
    pub fn into_entries(self) -> Vec<(String, String, Json)> {
        let place = |name: &str| self.path(name);
        let places: Vec<String> = self.fields.iter().map(|(name, _)| place(name)).collect();
        self.fields
            .into_iter()
            .zip(places)
            .map(|((name, value), path)| (name, path, value))
            .collect()
    }

    /// A text.
    ///
    /// # Errors
    /// It is missing, or something else.
    pub fn text(&mut self, name: &str) -> Result<String, JsonError> {
        match self.take(name)? {
            Json::Text(text) => Ok(text),
            _ => Err(self.error(name, "must be a text")),
        }
    }

    /// True or false.
    ///
    /// # Errors
    /// It is missing, or something else.
    pub fn boolean(&mut self, name: &str) -> Result<bool, JsonError> {
        match self.take(name)? {
            Json::Boolean(value) => Ok(value),
            _ => Err(self.error(name, "must be true or false")),
        }
    }

    /// A number from `least` to `most`.
    ///
    /// # Errors
    /// It is missing, something else, or out of range.
    pub fn number(&mut self, name: &str, least: f64, most: f64) -> Result<f64, JsonError> {
        match self.take(name)? {
            Json::Number(value) if (least..=most).contains(&value) => Ok(value),
            Json::Number(_) => Err(self.error(name, format!("must be from {least} to {most}"))),
            _ => Err(self.error(name, "must be a number")),
        }
    }

    /// A whole number from `least` to `most`.
    ///
    /// # Errors
    /// It is missing, something else, or out of range.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked to be in range
    pub fn whole(&mut self, name: &str, least: u32, most: u32) -> Result<u32, JsonError> {
        let value = self.number(name, f64::from(least), f64::from(most))?;
        if value.fract() == 0.0 {
            Ok(value as u32)
        } else {
            Err(self.error(name, "must be a whole number"))
        }
    }

    /// Every field was read: any other is a mistake, a typing error for instance.
    ///
    /// # Errors
    /// One was not read.
    pub fn finish(self) -> Result<(), JsonError> {
        match self.fields.first() {
            Some((name, _)) => Err(self.error(name, "is not a known field")),
            None => Ok(()),
        }
    }
}
