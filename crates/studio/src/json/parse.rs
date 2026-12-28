//! Reads JSON (RFC 8259), strictly.

use super::{Json, JsonError};

/// Arrays and objects inside one another, at most: far more than a scene needs, far less than the
/// stack holds.
pub const MAX_DEPTH: usize = 32;

/// Reads one JSON document.
///
/// # Errors
/// [`JsonError`] with the byte where the text stops being JSON. A field given twice, a number too
/// large and more than [`MAX_DEPTH`] levels are refused too.
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let mut reader = Reader { text, at: 0 };
    let value = reader.value(0)?;
    reader.skip_spaces();
    if reader.at == text.len() {
        Ok(value)
    } else {
        Err(reader.error("something after the end"))
    }
}

struct Reader<'a> {
    text: &'a str,
    /// Always between two characters.
    at: usize,
}

impl Reader<'_> {
    fn error(&self, problem: &str) -> JsonError {
        JsonError::new(format!("byte {}", self.at), problem)
    }

    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn skip_spaces(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len();
    }

    /// Goes past `expected` if it comes next.
    fn take(&mut self, expected: &str) -> bool {
        let there = self.rest().starts_with(expected);
        if there {
            self.at += expected.len();
        }
        there
    }

    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.skip_spaces();
        if depth > MAX_DEPTH {
            return Err(self.error("too many levels"));
        }
        match self.peek() {
            Some('{') => self.object(depth),
            Some('[') => self.array(depth),
            Some('"') => self.string().map(Json::Text),
            Some('-' | '0'..='9') => self.number(),
            _ if self.take("true") => Ok(Json::Boolean(true)),
            _ if self.take("false") => Ok(Json::Boolean(false)),
            _ if self.take("null") => Ok(Json::Null),
            _ => Err(self.error("a value was expected")),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.at += 1;
        let mut values = Vec::new();
        self.skip_spaces();
        if self.take("]") {
            return Ok(Json::Array(values));
        }
        loop {
            values.push(self.value(depth + 1)?);
            self.skip_spaces();
            if self.take("]") {
                return Ok(Json::Array(values));
            }
            if !self.take(",") {
                return Err(self.error("a comma or ] was expected"));
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.at += 1;
        let mut fields: Vec<(String, Json)> = Vec::new();
        self.skip_spaces();
        if self.take("}") {
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_spaces();
            if self.peek() != Some('"') {
                return Err(self.error("a field name was expected"));
            }
            let name = self.string()?;
            if fields.iter().any(|(known, _)| *known == name) {
                return Err(self.error("a field given twice"));
            }
            self.skip_spaces();
            if !self.take(":") {
                return Err(self.error("a colon was expected"));
            }
            fields.push((name, self.value(depth + 1)?));
            self.skip_spaces();
            if self.take("}") {
                return Ok(Json::Object(fields));
            }
            if !self.take(",") {
                return Err(self.error("a comma or } was expected"));
            }
        }
    }

    fn digits(&mut self) -> usize {
        let rest = self.rest();
        let count = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        self.at += count;
        count
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.at;
        self.take("-");
        let leading_zero = self.peek() == Some('0');
        let whole = self.digits();
        if whole == 0 || (leading_zero && whole > 1) {
            return Err(self.error("not a number"));
        }
        if self.take(".") && self.digits() == 0 {
            return Err(self.error("digits were expected"));
        }
        if self.take("e") || self.take("E") {
            if !self.take("+") {
                self.take("-");
            }
            if self.digits() == 0 {
                return Err(self.error("digits were expected"));
            }
        }
        self.text
            .get(start..self.at)
            .and_then(|digits| digits.parse().ok())
            .filter(|number: &f64| number.is_finite())
            .map(Json::Number)
            .ok_or_else(|| self.error("a number too large"))
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.at += 1;
        let mut text = String::new();
        loop {
            let Some(next) = self.peek() else {
                return Err(self.error("a string without an end"));
            };
            if next < ' ' {
                return Err(self.error("a control character in a string"));
            }
            self.at += next.len_utf8();
            match next {
                '"' => return Ok(text),
                '\\' => text.push(self.escape()?),
                _ => text.push(next),
            }
        }
    }

    fn escape(&mut self) -> Result<char, JsonError> {
        let Some(kind) = self.peek() else {
            return Err(self.error("a string without an end"));
        };
        self.at += kind.len_utf8();
        match kind {
            '"' | '\\' | '/' => Ok(kind),
            'b' => Ok('\u{8}'),
            'f' => Ok('\u{c}'),
            'n' => Ok('\n'),
            'r' => Ok('\r'),
            't' => Ok('\t'),
            'u' => self.unicode(),
            _ => Err(self.error("an unknown escape")),
        }
    }

    /// `\uXXXX`, or two of them for a character beyond the first 65 536.
    fn unicode(&mut self) -> Result<char, JsonError> {
        let mut units = vec![self.four_hex_digits()?];
        if (0xd800..0xdc00).contains(&units[0]) && self.take("\\u") {
            units.push(self.four_hex_digits()?);
        }
        let mut decoded = char::decode_utf16(units);
        match (decoded.next(), decoded.next()) {
            (Some(Ok(character)), None) => Ok(character),
            _ => Err(self.error("half a character")),
        }
    }

    fn four_hex_digits(&mut self) -> Result<u16, JsonError> {
        let unit = self
            .rest()
            .get(..4)
            .filter(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .and_then(|digits| u16::from_str_radix(digits, 16).ok())
            .ok_or_else(|| self.error("four hexadecimal digits were expected"))?;
        self.at += 4;
        Ok(unit)
    }
}
