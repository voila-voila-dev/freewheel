//! Why a platform is not getting the stream.

use core::fmt;

use crate::rtmp::PublishError;

/// Why a platform is not getting the stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Its name leads nowhere: often our own connection.
    UnknownHost(String),
    /// It did not answer.
    Unreachable(String),
    /// It answered, but is not proved to be who it says.
    NotTrusted(String),
    /// The connection was cut.
    Cut(String),
    /// It took nothing, or said nothing, for too long.
    Silent,
    /// It does not want the stream.
    Publish(PublishError),
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownHost(why) => write!(formatter, "address not found: {why}"),
            Self::Unreachable(why) => write!(formatter, "no answer: {why}"),
            Self::NotTrusted(why) => write!(formatter, "encryption failed: {why}"),
            Self::Cut(why) => write!(formatter, "connection cut: {why}"),
            Self::Silent => formatter.write_str("the platform stopped answering"),
            Self::Publish(error) => error.fmt(formatter),
        }
    }
}

impl core::error::Error for Problem {}

impl From<PublishError> for Problem {
    fn from(error: PublishError) -> Self {
        Self::Publish(error)
    }
}
