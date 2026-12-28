//! Values, as people read them.

use core::fmt::Write;

use studio::scene::ValueText;
use studio::show::Value;

/// Writes a value after what `text` already holds.
pub fn write_value(how: &ValueText, value: Option<&Value>, text: &mut String) {
    text.push_str(&how.before);
    match value {
        Some(Value::Text(value)) => text.push_str(value),
        Some(Value::Number(number)) => {
            let decimals = usize::try_from(how.decimals).unwrap_or(0);
            let start = text.len();
            // Writing in a `String` cannot fail.
            let _ = write!(text, "{number:.decimals$}");
            // "-0" and "-0.0" are zero.
            let is_zero = !text[start..].contains(|digit| matches!(digit, '1'..='9'));
            if is_zero && text[start..].starts_with('-') {
                text.remove(start);
            }
        }
        Some(Value::File(Some(file))) => text.push_str(file.as_str()),
        Some(Value::File(None)) | None => {}
    }
    text.push_str(&how.after);
}
