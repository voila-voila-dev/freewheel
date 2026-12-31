//! Where the upload of the recordings stands, for whoever looks at the box.
//!
//! `freewheel-sender` writes it to a file every second, as JSON; `freewheel-upload-status`, and
//! later the box's screen and the web pages, read it.

use std::fmt;

use bonding_protocol::freewheel::RecordingId;

use super::json::Json;

/// How the box is connected to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Connection {
    /// No modem or network has an address the box can use.
    #[default]
    NoNetwork,
    /// It has one; the server does not answer (yet).
    Connecting,
    /// The server answers.
    Connected,
}

/// What the upload does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UploadStage {
    /// Nothing goes now: no connection, or none of the links allowed to carry recordings.
    #[default]
    Waiting,
    /// Recordings go up.
    Uploading,
    /// Every recording is on the server's disk.
    AllSafe,
    /// The server's disk is full: the box asks again until there is room.
    ServerDiskFull,
    /// The server takes no recordings.
    ServerRefuses,
}

/// One recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingProgress {
    /// Its name for good, the one the server keeps it under; `None` for the moment it takes to draw it.
    pub id: Option<RecordingId>,
    /// Its file's name.
    pub name: String,
    /// Its length now.
    pub bytes: u64,
    /// Of that, on the server's disk.
    pub safe_bytes: u64,
    /// All of it is.
    pub safe: bool,
    /// The box could not read it last time; it tries again.
    pub unreadable: bool,
}

/// The upload as a whole. "Safe" always means on the server's disk, never only sent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UploadStatus {
    /// The connection.
    pub connection: Connection,
    /// What the upload does.
    pub stage: UploadStage,
    /// What reached the server's disk over the last seconds, in bit/s.
    pub rate_bps: u64,
    /// Every recording of the box, oldest first.
    pub recordings: Vec<RecordingProgress>,
}

const CONNECTIONS: [(Connection, &str); 3] = [
    (Connection::NoNetwork, "no_network"),
    (Connection::Connecting, "connecting"),
    (Connection::Connected, "connected"),
];
const STAGES: [(UploadStage, &str); 5] = [
    (UploadStage::Waiting, "waiting"),
    (UploadStage::Uploading, "uploading"),
    (UploadStage::AllSafe, "all_safe"),
    (UploadStage::ServerDiskFull, "server_disk_full"),
    (UploadStage::ServerRefuses, "server_refuses"),
];
const BITS_PER_BYTE: u64 = 8;
const PERCENT: u64 = 100;

impl UploadStatus {
    /// Recordings on the server's disk.
    #[must_use]
    pub fn safe_recordings(&self) -> usize {
        self.recordings
            .iter()
            .filter(|recording| recording.safe)
            .count()
    }

    /// Bytes of every recording.
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.recordings
            .iter()
            .map(|recording| recording.bytes)
            .sum()
    }

    /// Of them, those on the server's disk.
    #[must_use]
    pub fn safe_bytes(&self) -> u64 {
        self.recordings
            .iter()
            .map(|recording| recording.safe_bytes.min(recording.bytes))
            .sum()
    }

    /// Seconds left at the present rate; `None` when nothing goes.
    #[must_use]
    pub fn remaining_s(&self) -> Option<u64> {
        let left_bits = (self.total_bytes() - self.safe_bytes()).saturating_mul(BITS_PER_BYTE);
        left_bits.checked_div(self.rate_bps)
    }

    /// The status as JSON, on one line. The totals are there for readers that show only them.
    #[must_use]
    pub fn encode(&self) -> String {
        let recordings = self
            .recordings
            .iter()
            .map(|recording| {
                object([
                    (
                        "id",
                        recording
                            .id
                            .map_or(Json::Null, |id| Json::Text(id.to_string())),
                    ),
                    ("name", Json::Text(recording.name.clone())),
                    ("bytes", Json::Number(recording.bytes)),
                    ("safe_bytes", Json::Number(recording.safe_bytes)),
                    ("safe", Json::Bool(recording.safe)),
                    ("unreadable", Json::Bool(recording.unreadable)),
                ])
            })
            .collect();
        let mut out = String::new();
        object([
            ("connection", name_of(&CONNECTIONS, self.connection)),
            ("upload", name_of(&STAGES, self.stage)),
            (
                "safe_recordings",
                Json::Number(self.safe_recordings() as u64),
            ),
            (
                "total_recordings",
                Json::Number(self.recordings.len() as u64),
            ),
            ("safe_bytes", Json::Number(self.safe_bytes())),
            ("total_bytes", Json::Number(self.total_bytes())),
            ("rate_bps", Json::Number(self.rate_bps)),
            (
                "remaining_s",
                self.remaining_s().map_or(Json::Null, Json::Number),
            ),
            ("recordings", Json::List(recordings)),
        ])
        .write(&mut out);
        out.push('\n');
        out
    }

    /// Reads a status written by [`encode`](Self::encode); `None` for anything else.
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        let json = Json::parse(text)?;
        Some(Self {
            connection: named(&CONNECTIONS, json.get("connection")?)?,
            stage: named(&STAGES, json.get("upload")?)?,
            rate_bps: json.get("rate_bps")?.number()?,
            recordings: json
                .get("recordings")?
                .list()?
                .iter()
                .map(|recording| {
                    let id = match recording.get("id")? {
                        Json::Null => None,
                        id => Some(RecordingId::from_hex(id.text()?)?),
                    };
                    Some(RecordingProgress {
                        id,
                        name: recording.get("name")?.text()?.to_owned(),
                        bytes: recording.get("bytes")?.number()?,
                        safe_bytes: recording.get("safe_bytes")?.number()?,
                        safe: recording.get("safe")?.bool()?,
                        unreadable: recording.get("unreadable")?.bool()?,
                    })
                })
                .collect::<Option<_>>()?,
        })
    }
}

/// One sentence, then one line per recording.
impl fmt::Display for UploadStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.connection {
            Connection::NoNetwork => "No network",
            Connection::Connecting => "Looking for the server",
            Connection::Connected => "Connected",
        })?;
        if self.recordings.is_empty() {
            return writeln!(formatter, ", no recording.");
        }
        let total = self.recordings.len();
        if self.stage == UploadStage::AllSafe {
            write!(formatter, ", all {total} recordings safe on the server")?;
        } else {
            write!(
                formatter,
                ", {} of {total} recordings safe on the server, {} left",
                self.safe_recordings(),
                Size(self.total_bytes() - self.safe_bytes())
            )?;
        }
        match self.stage {
            UploadStage::Uploading => {
                if let Some(remaining_s) = self.remaining_s() {
                    write!(formatter, ", about {}", Span(remaining_s))?;
                }
            }
            UploadStage::Waiting => formatter.write_str(", waiting for a connection")?,
            UploadStage::ServerDiskFull => formatter.write_str(", the server's disk is full")?,
            UploadStage::ServerRefuses => {
                formatter.write_str(", the server takes no recordings")?;
            }
            UploadStage::AllSafe => {}
        }
        writeln!(formatter, ".")?;
        for recording in &self.recordings {
            let percent = (recording.safe_bytes.min(recording.bytes) * PERCENT)
                .checked_div(recording.bytes)
                .unwrap_or(0);
            write!(
                formatter,
                "  {}  {}  ",
                recording.name,
                Size(recording.bytes)
            )?;
            if recording.safe {
                writeln!(formatter, "safe")?;
            } else if recording.unreadable {
                writeln!(formatter, "{percent} %, cannot be read")?;
            } else {
                writeln!(formatter, "{percent} %")?;
            }
        }
        Ok(())
    }
}

/// Bytes, in the unit people read.
struct Size(u64);

impl fmt::Display for Size {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        const UNITS: [(u64, &str); 3] = [(1_000_000_000, "GB"), (1_000_000, "MB"), (1_000, "kB")];
        for (unit, name) in UNITS {
            if self.0 >= unit {
                let tenths = self.0 / (unit / 10);
                // One decimal while it says something.
                return if tenths < 100 {
                    write!(formatter, "{}.{} {name}", tenths / 10, tenths % 10)
                } else {
                    write!(formatter, "{} {name}", tenths / 10)
                };
            }
        }
        write!(formatter, "{} bytes", self.0)
    }
}

/// Seconds, as people say them.
struct Span(u64);

impl fmt::Display for Span {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let minutes = self.0.div_ceil(60);
        if minutes < 60 {
            write!(formatter, "{minutes} min")
        } else {
            write!(formatter, "{} h {:02}", minutes / 60, minutes % 60)
        }
    }
}

fn object<const FIELDS: usize>(fields: [(&str, Json); FIELDS]) -> Json {
    Json::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

fn name_of<T: PartialEq + Copy>(names: &[(T, &str)], value: T) -> Json {
    names
        .iter()
        .find(|(known, _)| *known == value)
        .map_or(Json::Null, |(_, name)| Json::Text((*name).to_owned()))
}

fn named<T: Copy>(names: &[(T, &str)], json: &Json) -> Option<T> {
    let text = json.text()?;
    names
        .iter()
        .find(|(_, name)| *name == text)
        .map(|(value, _)| *value)
}
