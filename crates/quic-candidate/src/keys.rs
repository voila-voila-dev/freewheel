//! Ed25519 keys for TLS raw public keys (RFC 7250): one per side, made per lab run, as
//! `freewheel-keygen` does for our transport. A key file holds the PKCS#8 document; its
//! public key is the hex of the `SubjectPublicKeyInfo`, one per line in an authorised list.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};

/// DER prefix of an Ed25519 `SubjectPublicKeyInfo` (RFC 8410 §4), before the 32 key bytes.
const ED25519_SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

/// Why a key could not be made or read.
#[derive(Debug)]
pub enum KeyError {
    /// The file could not be read or written.
    Io(io::Error),
    /// Not a key this crate made.
    Invalid(String),
}

impl fmt::Display for KeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "{error}"),
            Self::Invalid(what) => write!(formatter, "invalid key: {what}"),
        }
    }
}

impl From<io::Error> for KeyError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// A private key and its public key as a `SubjectPublicKeyInfo`.
pub struct KeyFile {
    /// The PKCS#8 document.
    pub pkcs8: Vec<u8>,
    /// The public key, DER `SubjectPublicKeyInfo`.
    pub public_spki: Vec<u8>,
}

impl KeyFile {
    /// A new random key.
    ///
    /// # Errors
    /// No randomness.
    pub fn generate() -> Result<Self, KeyError> {
        let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| KeyError::Invalid("no randomness".to_owned()))?;
        Self::from_pkcs8(document.as_ref().to_vec())
    }

    /// Reads a key file.
    ///
    /// # Errors
    /// Unreadable, or not an Ed25519 PKCS#8 document.
    pub fn read(path: &Path) -> Result<Self, KeyError> {
        Self::from_pkcs8(fs::read(path)?)
    }

    fn from_pkcs8(pkcs8: Vec<u8>) -> Result<Self, KeyError> {
        let pair = Ed25519KeyPair::from_pkcs8(&pkcs8)
            .map_err(|error| KeyError::Invalid(error.to_string()))?;
        let public_spki = spki_of(pair.public_key().as_ref());
        Ok(Self { pkcs8, public_spki })
    }

    /// The public key as one hex line.
    #[must_use]
    pub fn public_hex(&self) -> String {
        to_hex(&self.public_spki)
    }
}

/// The `SubjectPublicKeyInfo` of a raw Ed25519 public key.
#[must_use]
pub fn spki_of(public_key: &[u8]) -> Vec<u8> {
    let mut spki = ED25519_SPKI_PREFIX.to_vec();
    spki.extend_from_slice(public_key);
    spki
}

/// Reads public keys: the first word of each non-empty line that is not a comment, in hex.
///
/// # Errors
/// Unreadable, or a word that is not hex.
pub fn read_public_keys(path: &Path) -> Result<Vec<Vec<u8>>, KeyError> {
    parse_public_keys(&fs::read_to_string(path)?)
}

/// [`read_public_keys`] on the text of the file.
///
/// # Errors
/// A word that is not hex.
pub fn parse_public_keys(text: &str) -> Result<Vec<Vec<u8>>, KeyError> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_whitespace().next())
        .map(|word| from_hex(word).ok_or_else(|| KeyError::Invalid(format!("not hex: {word}"))))
        .collect()
}

/// Lowercase hex.
#[must_use]
pub fn to_hex(bytes: &[u8]) -> String {
    use fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(text.get(index..index + 2)?, 16).ok())
        .collect()
}
