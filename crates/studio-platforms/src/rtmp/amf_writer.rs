//! Writes AMF0, how RTMP says names, numbers and objects.

pub const NUMBER: u8 = 0;
pub const BOOLEAN: u8 = 1;
pub const TEXT: u8 = 2;
pub const OBJECT: u8 = 3;
pub const NULL: u8 = 5;
pub const ARRAY: u8 = 8;
pub const OBJECT_END: u8 = 9;

/// Writes values one after the other.
#[derive(Debug, Default)]
pub struct AmfWriter {
    bytes: Vec<u8>,
}

impl AmfWriter {
    /// A number.
    pub fn number(&mut self, number: f64) -> &mut Self {
        self.bytes.push(NUMBER);
        self.bytes.extend_from_slice(&number.to_be_bytes());
        self
    }

    /// True or false.
    pub fn boolean(&mut self, value: bool) -> &mut Self {
        self.bytes.extend_from_slice(&[BOOLEAN, u8::from(value)]);
        self
    }

    /// A text, cut at 65535 bytes: none of ours comes near.
    pub fn text(&mut self, text: &str) -> &mut Self {
        self.bytes.push(TEXT);
        self.name(text)
    }

    /// Nothing.
    pub fn null(&mut self) -> &mut Self {
        self.bytes.push(NULL);
        self
    }

    /// Begins an object: then a [`name`](Self::name) and a value for each field, and
    /// [`end_object`](Self::end_object).
    pub fn begin_object(&mut self) -> &mut Self {
        self.bytes.push(OBJECT);
        self
    }

    /// Begins an array with names, filled and ended as an object.
    pub fn begin_array(&mut self, fields: u32) -> &mut Self {
        self.bytes.push(ARRAY);
        self.bytes.extend_from_slice(&fields.to_be_bytes());
        self
    }

    /// The name of a field.
    pub fn name(&mut self, name: &str) -> &mut Self {
        let length = u16::try_from(name.len()).unwrap_or(u16::MAX);
        self.bytes.extend_from_slice(&length.to_be_bytes());
        self.bytes.extend(name.bytes().take(usize::from(length)));
        self
    }

    /// Ends an object or an array.
    pub fn end_object(&mut self) -> &mut Self {
        self.bytes.extend_from_slice(&[0, 0, OBJECT_END]);
        self
    }

    /// Everything written.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}
