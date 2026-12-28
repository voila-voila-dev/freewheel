//! Writes JSON, one field a line, for a person to read.

use core::fmt::{self, Write};

use super::Json;

impl fmt::Display for Json {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write(self, 0, formatter)
    }
}

fn write(value: &Json, level: usize, out: &mut fmt::Formatter<'_>) -> fmt::Result {
    match value {
        Json::Null => out.write_str("null"),
        Json::Boolean(value) => write!(out, "{value}"),
        // The shortest text that reads back as the same number.
        Json::Number(value) => write!(out, "{value}"),
        Json::Text(text) => string(text, out),
        Json::Array(values) => list(
            ['[', ']'],
            values,
            |value, out| write(value, level + 1, out),
            level,
            out,
        ),
        Json::Object(fields) => list(
            ['{', '}'],
            fields,
            |(name, value), out| {
                string(name, out)?;
                out.write_str(": ")?;
                write(value, level + 1, out)
            },
            level,
            out,
        ),
    }
}

fn list<T>(
    [open, close]: [char; 2],
    items: &[T],
    each: impl Fn(&T, &mut fmt::Formatter<'_>) -> fmt::Result,
    level: usize,
    out: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let new_line = |level: usize, out: &mut fmt::Formatter<'_>| {
        write!(out, "\n{:width$}", "", width = level * 2)
    };
    out.write_char(open)?;
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.write_char(',')?;
        }
        new_line(level + 1, out)?;
        each(item, out)?;
    }
    if !items.is_empty() {
        new_line(level, out)?;
    }
    out.write_char(close)
}

fn string(text: &str, out: &mut fmt::Formatter<'_>) -> fmt::Result {
    out.write_char('"')?;
    for character in text.chars() {
        match character {
            '"' => out.write_str("\\\"")?,
            '\\' => out.write_str("\\\\")?,
            '\n' => out.write_str("\\n")?,
            control if control < ' ' => write!(out, "\\u{:04x}", u32::from(control))?,
            _ => out.write_char(character)?,
        }
    }
    out.write_char('"')
}
