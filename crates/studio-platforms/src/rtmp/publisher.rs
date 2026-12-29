//! One connection to a platform, from the first byte to the end of the stream.

use core::fmt;

use super::amf_reader::{AmfReader, AmfValue};
use super::amf_writer::AmfWriter;
use super::chunk_reader::{ChunkReader, Malformed};
use super::chunk_writer::ChunkWriter;
use super::handshake::{SERVER_BYTES, hello, server_part};
use super::message::{Message, MessageKind};
use super::{Address, StreamKey};

/// The size of our chunks: large enough that their headers cost nothing.
const CHUNK_SIZE: u32 = 4096;
/// The longest message a server has a reason to send us.
const LARGEST_ANSWER: usize = 64 * 1024;
/// The longest reason we repeat.
const LONGEST_REASON: usize = 200;

/// The numbers of our commands, which the answers repeat.
const CONNECT: f64 = 1.0;
const RELEASE: f64 = 2.0;
const PREPARE: f64 = 3.0;
const CREATE_STREAM: f64 = 4.0;
const NO_ANSWER: f64 = 0.0;

const PING: u16 = 6;
const PONG: u16 = 7;

/// Why a connection cannot go on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishError {
    /// The other side does not speak RTMP.
    NotRtmp,
    /// The platform does not want the stream, in its own words, without the key.
    Refused(String),
}

impl fmt::Display for PublishError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRtmp => formatter.write_str("the server does not speak RTMP"),
            Self::Refused(reason) => write!(formatter, "refused: {reason}"),
        }
    }
}

impl core::error::Error for PublishError {}

impl From<Malformed> for PublishError {
    fn from(_: Malformed) -> Self {
        Self::NotRtmp
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Handshake,
    Connecting,
    CreatingStream,
    Asking,
    Accepted,
}

/// One connection to a platform: [`receive`](Self::receive) what it says, send
/// [`outgoing`](Self::outgoing), and once [`accepted`](Self::accepted), give the stream.
#[derive(Debug)]
pub struct Publisher {
    address: Address,
    key: StreamKey,
    stage: Stage,
    /// The server's handshake, until it is whole.
    greeting: Vec<u8>,
    reader: ChunkReader,
    writer: ChunkWriter,
    outgoing: Vec<u8>,
    sent: usize,
    /// The number the server gave the stream.
    stream: u32,
    received_bytes: u32,
    told_bytes: u32,
    window_bytes: Option<u32>,
}

impl Publisher {
    /// Begins: the first bytes are ready to send.
    #[must_use]
    pub fn new(address: Address, key: StreamKey) -> Self {
        let mut outgoing = Vec::new();
        hello(&mut outgoing);
        Self {
            address,
            key,
            stage: Stage::Handshake,
            greeting: Vec::new(),
            reader: ChunkReader::new(LARGEST_ANSWER),
            writer: ChunkWriter::default(),
            outgoing,
            sent: 0,
            stream: 0,
            received_bytes: 0,
            told_bytes: 0,
            window_bytes: None,
        }
    }

    /// What is ready to send.
    #[must_use]
    pub fn outgoing(&self) -> &[u8] {
        self.outgoing.get(self.sent..).unwrap_or_default()
    }

    /// That many bytes of it were sent.
    pub fn sent(&mut self, bytes: usize) {
        self.sent = self.sent.saturating_add(bytes);
        if self.sent >= self.outgoing.len() {
            self.outgoing.clear();
            self.sent = 0;
        }
    }

    /// The platform takes the stream.
    #[must_use]
    pub fn accepted(&self) -> bool {
        self.stage == Stage::Accepted
    }

    /// One message of the stream, once accepted.
    pub fn publish(&mut self, kind: MessageKind, timestamp_ms: u32, body: &[u8]) {
        self.writer
            .write(kind, timestamp_ms, self.stream, body, &mut self.outgoing);
    }

    /// Says the stream is over, so that the platform does not wait for it to come back.
    pub fn end(&mut self) {
        if self.stage != Stage::Accepted {
            return;
        }
        let key = self.key.clone();
        self.command(0, "FCUnpublish", NO_ANSWER, |writer| {
            writer.null().text(key.secret());
        });
        let stream = f64::from(self.stream);
        self.command(0, "deleteStream", NO_ANSWER, |writer| {
            writer.null().number(stream);
        });
    }

    /// Takes what the server said.
    ///
    /// # Errors
    /// The connection is of no more use.
    pub fn receive(&mut self, bytes: &[u8]) -> Result<(), PublishError> {
        let mut bytes = bytes;
        if self.stage == Stage::Handshake {
            let missing = SERVER_BYTES - self.greeting.len();
            let (greeting, rest) = bytes.split_at(missing.min(bytes.len()));
            self.greeting.extend_from_slice(greeting);
            bytes = rest;
            let Some(said) = self.greeting.first_chunk() else {
                return Ok(());
            };
            let part = server_part(said).ok_or(PublishError::NotRtmp)?;
            self.outgoing.extend_from_slice(part);
            self.greeting = Vec::new();
            self.connect();
        }
        self.count(bytes.len());
        self.reader.receive(bytes);
        while let Some(message) = self.reader.next_message()? {
            self.obey(&message)?;
        }
        Ok(())
    }

    fn count(&mut self, bytes: usize) {
        let bytes = u32::try_from(bytes).unwrap_or(u32::MAX);
        self.received_bytes = self.received_bytes.wrapping_add(bytes);
        let untold = self.received_bytes.wrapping_sub(self.told_bytes);
        if self.window_bytes.is_some_and(|window| untold >= window) {
            self.told_bytes = self.received_bytes;
            let body = self.received_bytes.to_be_bytes();
            self.control(MessageKind::Received, &body);
        }
    }

    fn control(&mut self, kind: MessageKind, body: &[u8]) {
        self.writer.write(kind, 0, 0, body, &mut self.outgoing);
    }

    fn command(
        &mut self,
        stream: u32,
        name: &str,
        number: f64,
        arguments: impl FnOnce(&mut AmfWriter),
    ) {
        let mut writer = AmfWriter::default();
        writer.text(name).number(number);
        arguments(&mut writer);
        let body = writer.into_bytes();
        self.writer
            .write(MessageKind::Command, 0, stream, &body, &mut self.outgoing);
    }

    fn connect(&mut self) {
        self.stage = Stage::Connecting;
        self.writer
            .change_chunk_size(CHUNK_SIZE, &mut self.outgoing);
        let application = self.address.application.clone();
        let url = self.address.to_string();
        self.command(0, "connect", CONNECT, |writer| {
            writer.begin_object();
            writer.name("app").text(&application);
            writer.name("type").text("nonprivate");
            // Some servers only take streams from something that calls itself so.
            writer
                .name("flashVer")
                .text("FMLE/3.0 (compatible; freewheel)");
            writer.name("tcUrl").text(&url);
            writer.end_object();
        });
    }

    fn create_stream(&mut self) {
        self.stage = Stage::CreatingStream;
        let key = self.key.clone();
        // Not in the protocol, but expected by some platforms; others answer with an error of no weight.
        for (name, number) in [("releaseStream", RELEASE), ("FCPublish", PREPARE)] {
            self.command(0, name, number, |writer| {
                writer.null().text(key.secret());
            });
        }
        self.command(0, "createStream", CREATE_STREAM, |writer| {
            writer.null();
        });
    }

    fn ask(&mut self, stream: u32) {
        self.stage = Stage::Asking;
        self.stream = stream;
        let key = self.key.clone();
        self.command(stream, "publish", NO_ANSWER, |writer| {
            writer.null().text(key.secret()).text("live");
        });
    }

    fn obey(&mut self, message: &Message) -> Result<(), PublishError> {
        match message.kind {
            MessageKind::Window => {
                let window = message
                    .body
                    .first_chunk()
                    .map(|size| u32::from_be_bytes(*size));
                self.window_bytes = window.filter(|size| *size > 0);
            }
            MessageKind::UserControl => {
                if let Some(([high, low], said)) = message.body.split_first_chunk()
                    && u16::from_be_bytes([*high, *low]) == PING
                    && said.len() == 4
                {
                    let pong = [&PONG.to_be_bytes(), said].concat();
                    self.control(MessageKind::UserControl, &pong);
                }
            }
            MessageKind::Command => self.hear(&message.body)?,
            _ => {}
        }
        Ok(())
    }

    fn hear(&mut self, command: &[u8]) -> Result<(), PublishError> {
        let mut values = AmfReader::new(command);
        let (Some(AmfValue::Text(name)), Some(AmfValue::Number(number))) =
            (values.next(), values.next())
        else {
            return Ok(());
        };
        let first = values.next().unwrap_or(AmfValue::Null);
        let second = values.next().unwrap_or(AmfValue::Null);
        let answers = |ours: f64| (number - ours).abs() < 0.5;
        match (name.as_str(), self.stage) {
            ("_result", Stage::Connecting) if answers(CONNECT) => self.create_stream(),
            ("_result", Stage::CreatingStream) if answers(CREATE_STREAM) => {
                let AmfValue::Number(stream) = second else {
                    return Err(PublishError::NotRtmp);
                };
                self.ask(whole(stream).ok_or(PublishError::NotRtmp)?);
            }
            ("_error", _) if answers(CONNECT) || answers(CREATE_STREAM) => {
                return Err(self.refusal(&second));
            }
            ("onStatus", stage) => {
                if second.text_of("level") == Some("error") {
                    return Err(self.refusal(&second));
                }
                if stage == Stage::Asking
                    && second.text_of("code") == Some("NetStream.Publish.Start")
                {
                    self.stage = Stage::Accepted;
                }
            }
            ("close", _) => return Err(self.refusal(&first)),
            _ => {}
        }
        Ok(())
    }

    fn refusal(&self, said: &AmfValue) -> PublishError {
        let said = [said.text_of("code"), said.text_of("description")]
            .into_iter()
            .flatten()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let reason = if said.is_empty() {
            "no reason given".to_owned()
        } else {
            // It ends up in a log and on a page.
            self.key
                .hide_in(&said)
                .chars()
                .map(|letter| if letter.is_control() { ' ' } else { letter })
                .take(LONGEST_REASON)
                .collect()
        };
        PublishError::Refused(reason)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked
fn whole(number: f64) -> Option<u32> {
    (0.0..=f64::from(u32::MAX))
        .contains(&number)
        .then_some(number as u32)
}
