//! What the two sides tell each other.

/// One message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// What it is.
    pub kind: MessageKind,
    /// Its time, in milliseconds; back to 0 after 49 days.
    pub timestamp_ms: u32,
    /// Which stream of the connection it is about; 0 for the connection itself.
    pub stream: u32,
    /// What it holds.
    pub body: Vec<u8>,
}

/// What a message is, by its number in the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// The chunks that follow have another size.
    ChunkSize,
    /// Forget the message begun on this chunk stream.
    Abort,
    /// So many bytes were received.
    Received,
    /// `Ping`, its answer, and others.
    UserControl,
    /// Say what was received every so many bytes.
    Window,
    /// The other side limits what it takes in flight.
    PeerBandwidth,
    /// A sound.
    Sound,
    /// A picture.
    Picture,
    /// What the stream says of itself.
    Details,
    /// A command or its answer.
    Command,
    /// Something else, of no use here.
    Other(u8),
}

const KINDS: [(u8, MessageKind); 10] = [
    (1, MessageKind::ChunkSize),
    (2, MessageKind::Abort),
    (3, MessageKind::Received),
    (4, MessageKind::UserControl),
    (5, MessageKind::Window),
    (6, MessageKind::PeerBandwidth),
    (8, MessageKind::Sound),
    (9, MessageKind::Picture),
    (18, MessageKind::Details),
    (20, MessageKind::Command),
];

impl MessageKind {
    /// From its number.
    #[must_use]
    pub fn from_number(number: u8) -> Self {
        KINDS
            .iter()
            .find(|(known, _)| *known == number)
            .map_or(Self::Other(number), |(_, kind)| *kind)
    }

    /// Its number.
    #[must_use]
    pub fn number(self) -> u8 {
        if let Self::Other(number) = self {
            return number;
        }
        KINDS
            .iter()
            .find(|(_, kind)| *kind == self)
            .map_or(0, |(number, _)| *number)
    }

    /// The chunk stream we send it on: pictures and sounds apart, so that one can overtake the other.
    pub(super) const fn chunk_stream(self) -> u8 {
        match self {
            Self::Command => 3,
            Self::Sound => 4,
            Self::Picture => 6,
            Self::Details => 5,
            _ => 2,
        }
    }
}
