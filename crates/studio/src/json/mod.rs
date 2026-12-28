//! JSON, read and written: scenes and saved state are files a person may open.

mod fields;
mod json_error;
mod parse;
mod value;
mod write;

pub(crate) use fields::{Fields, elements};
pub use json_error::JsonError;
pub use parse::{MAX_DEPTH, parse};
pub use value::Json;
