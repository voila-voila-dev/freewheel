//! Takes an object apart, field by field, and says what is missing, wrong or unknown.

use super::{Json, JsonError};

/// The fields of one object, not read yet.
pub struct Fields {
    path: String,
    fields: Vec<(String, Json)>,
}

/// The elements of an array, each with its path.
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
    pub fn of(value: Json, path: impl Into<String>) -> Result<Self, JsonError> {
        let path = path.into();
        match value {
            Json::Object(fields) => Ok(Self { path, fields }),
            _ => Err(JsonError::new(path, "must be an object")),
        }
    }

    pub fn path(&self, name: &str) -> String {
        if self.path.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", self.path)
        }
    }

    pub fn error(&self, name: &str, problem: impl Into<String>) -> JsonError {
        JsonError::new(self.path(name), problem)
    }

    /// Takes a field that must be there.
    pub fn take(&mut self, name: &str) -> Result<Json, JsonError> {
        self.fields
            .iter()
            .position(|(known, _)| known == name)
            .map(|at| self.fields.remove(at).1)
            .ok_or_else(|| self.error(name, "is missing"))
    }

    pub fn object(&mut self, name: &str) -> Result<Self, JsonError> {
        Self::of(self.take(name)?, self.path(name))
    }

    pub fn list(&mut self, name: &str) -> Result<Vec<(String, Json)>, JsonError> {
        elements(self.take(name)?, &self.path(name))
    }

    pub fn text(&mut self, name: &str) -> Result<String, JsonError> {
        match self.take(name)? {
            Json::Text(text) => Ok(text),
            _ => Err(self.error(name, "must be a text")),
        }
    }

    pub fn boolean(&mut self, name: &str) -> Result<bool, JsonError> {
        match self.take(name)? {
            Json::Boolean(value) => Ok(value),
            _ => Err(self.error(name, "must be true or false")),
        }
    }

    /// A number from `least` to `most`.
    pub fn number(&mut self, name: &str, least: f64, most: f64) -> Result<f64, JsonError> {
        match self.take(name)? {
            Json::Number(value) if (least..=most).contains(&value) => Ok(value),
            Json::Number(_) => Err(self.error(name, format!("must be from {least} to {most}"))),
            _ => Err(self.error(name, "must be a number")),
        }
    }

    /// Every field was read: any other is a mistake, a typing error for instance.
    pub fn finish(self) -> Result<(), JsonError> {
        match self.fields.first() {
            Some((name, _)) => Err(self.error(name, "is not a known field")),
            None => Ok(()),
        }
    }
}
