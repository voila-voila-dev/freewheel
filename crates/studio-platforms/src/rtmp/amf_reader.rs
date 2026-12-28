//! Reads AMF0, as servers write it.

use super::amf_writer::{ARRAY, BOOLEAN, NULL, NUMBER, OBJECT, OBJECT_END, TEXT};

const UNDEFINED: u8 = 6;
const LIST: u8 = 10;
const DATE: u8 = 11;
const LONG_TEXT: u8 = 12;
/// A date is a number and a time zone nobody uses.
const DATE_BYTES: usize = 10;
/// How deep objects may hold others: a server that goes further wants to exhaust us.
const DEEPEST: usize = 8;

/// A value a server said.
#[derive(Debug, Clone, PartialEq)]
pub enum AmfValue {
    /// A number.
    Number(f64),
    /// True or false.
    Boolean(bool),
    /// A text; what is not UTF-8 in it is replaced.
    Text(String),
    /// Fields with their names.
    Object(Vec<(String, AmfValue)>),
    /// Nothing, or something that is of no use here.
    Null,
}

impl AmfValue {
    /// The text of this field of an object.
    #[must_use]
    pub fn text_of(&self, name: &str) -> Option<&str> {
        let Self::Object(fields) = self else {
            return None;
        };
        fields.iter().find_map(|(field, value)| match value {
            Self::Text(text) if field == name => Some(text.as_str()),
            _ => None,
        })
    }
}

/// Reads values one after the other, until the end or what cannot be read.
#[derive(Debug)]
pub struct AmfReader<'a> {
    rest: &'a [u8],
}

impl<'a> AmfReader<'a> {
    /// Over these bytes.
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(length)?;
        self.rest = rest;
        Some(taken)
    }

    fn array<const LENGTH: usize>(&mut self) -> Option<[u8; LENGTH]> {
        self.take(LENGTH)?.try_into().ok()
    }

    fn short_text(&mut self) -> Option<String> {
        let length = u16::from_be_bytes(self.array()?);
        self.text(usize::from(length))
    }

    fn text(&mut self, length: usize) -> Option<String> {
        self.take(length)
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }

    fn fields(&mut self, depth: usize) -> Option<AmfValue> {
        let mut fields = Vec::new();
        loop {
            let name = self.short_text()?;
            if name.is_empty() && self.rest.first() == Some(&OBJECT_END) {
                self.take(1)?;
                return Some(AmfValue::Object(fields));
            }
            fields.push((name, self.value(depth + 1)?));
        }
    }

    fn value(&mut self, depth: usize) -> Option<AmfValue> {
        if depth > DEEPEST {
            return None;
        }
        let [kind] = self.array()?;
        Some(match kind {
            NUMBER => AmfValue::Number(f64::from_be_bytes(self.array()?)),
            BOOLEAN => AmfValue::Boolean(self.array::<1>()? != [0]),
            TEXT => AmfValue::Text(self.short_text()?),
            LONG_TEXT => {
                let length = u32::from_be_bytes(self.array()?);
                AmfValue::Text(self.text(usize::try_from(length).ok()?)?)
            }
            OBJECT => self.fields(depth)?,
            ARRAY => {
                // How many fields it says it has: often wrong, and the end is marked.
                self.array::<4>()?;
                self.fields(depth)?
            }
            LIST => {
                for _ in 0..u32::from_be_bytes(self.array()?) {
                    self.value(depth + 1)?;
                }
                AmfValue::Null
            }
            DATE => {
                self.take(DATE_BYTES)?;
                AmfValue::Null
            }
            NULL | UNDEFINED => AmfValue::Null,
            _ => return None,
        })
    }
}

impl Iterator for AmfReader<'_> {
    type Item = AmfValue;

    fn next(&mut self) -> Option<AmfValue> {
        let value = self.value(0);
        if value.is_none() {
            self.rest = &[];
        }
        value
    }
}
