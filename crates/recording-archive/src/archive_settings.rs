//! How the recordings are archived, read from the environment by `freewheel-archiver`.

use std::path::PathBuf;
use std::time::Duration;

use bonding_receiver::freewheel::{DIRECTORY_VARIABLE, SettingError};

/// The storage's host name: switches the archive on.
pub const HOST_VARIABLE: &str = "FREEWHEEL_ARCHIVE_HOST";
/// [`StorageAccess::port`].
pub const PORT_VARIABLE: &str = "FREEWHEEL_ARCHIVE_PORT";
/// [`StorageAccess::user`].
pub const USER_VARIABLE: &str = "FREEWHEEL_ARCHIVE_USER";
/// [`StorageAccess::private_key`].
pub const KEY_VARIABLE: &str = "FREEWHEEL_ARCHIVE_KEY";
/// [`StorageAccess::known_hosts`].
pub const KNOWN_HOSTS_VARIABLE: &str = "FREEWHEEL_ARCHIVE_KNOWN_HOSTS";
/// [`StorageAccess::directory`].
pub const STORAGE_DIRECTORY_VARIABLE: &str = "FREEWHEEL_ARCHIVE_DIRECTORY";
/// [`ArchiveSettings::names_directory`].
pub const NAMES_DIRECTORY_VARIABLE: &str = "FREEWHEEL_ARCHIVE_NAMES_DIR";
/// [`ArchiveSettings::keep_local`], in seconds.
pub const KEEP_LOCAL_VARIABLE: &str = "FREEWHEEL_ARCHIVE_KEEP_LOCAL_S";
/// [`ArchiveSettings::settle`], in seconds.
pub const SETTLE_VARIABLE: &str = "FREEWHEEL_ARCHIVE_SETTLE_S";
/// [`ArchiveSettings::period`], in seconds.
pub const PERIOD_VARIABLE: &str = "FREEWHEEL_ARCHIVE_PERIOD_S";

/// Default [`StorageAccess::port`]: where a Hetzner Storage Box has SFTP and commands. Its port 22 has SFTP alone.
pub const DEFAULT_PORT: u16 = 23;
/// Default [`StorageAccess::directory`].
pub const DEFAULT_STORAGE_DIRECTORY: &str = "recordings";
/// Default [`ArchiveSettings::keep_local`]: 3 days (`docs/technical/decisions.md`, 2026-12-28).
pub const DEFAULT_KEEP_LOCAL: Duration = Duration::from_hours(72);
/// Default [`ArchiveSettings::settle`]: a camera that pauses is not a recording that ended.
pub const DEFAULT_SETTLE: Duration = Duration::from_mins(10);
/// Default [`ArchiveSettings::period`].
pub const DEFAULT_PERIOD: Duration = Duration::from_mins(1);
/// Characters a host, a user or a directory may have, besides letters and digits: none is read as an option or a
/// command.
const PLAIN_CHARACTERS: &str = "._-";

/// How to reach the storage, over SSH.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageAccess {
    /// Its name or address ([`HOST_VARIABLE`]).
    pub host: String,
    /// Its SSH port ([`PORT_VARIABLE`], default [`DEFAULT_PORT`]).
    pub port: u16,
    /// Who the archiver is there ([`USER_VARIABLE`]).
    pub user: String,
    /// The file of the private key that opens it, without a passphrase ([`KEY_VARIABLE`]). Only its path is ever read or
    /// shown here.
    pub private_key: PathBuf,
    /// The file that holds the storage's own public key, in OpenSSH's `known_hosts` format; any other storage is refused
    /// ([`KNOWN_HOSTS_VARIABLE`]).
    pub known_hosts: PathBuf,
    /// Where the recordings go there, from the user's home ([`STORAGE_DIRECTORY_VARIABLE`], default
    /// [`DEFAULT_STORAGE_DIRECTORY`]).
    pub directory: String,
}

/// What is archived, where and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveSettings {
    /// Where `freewheel-receiver` keeps the recordings (`FREEWHEEL_RECORDING_DIR`, the same variable).
    pub recordings: PathBuf,
    /// The storage.
    pub storage: StorageAccess,
    /// Where the boxes' last upload status is kept, for the recordings' real names
    /// ([`RecordingNames`](super::RecordingNames), [`NAMES_DIRECTORY_VARIABLE`]). Without it, a recording is
    /// called by its id.
    pub names_directory: Option<PathBuf>,
    /// How long the server's copy stays once the storage has the recording ([`KEEP_LOCAL_VARIABLE`], default
    /// [`DEFAULT_KEEP_LOCAL`]).
    pub keep_local: Duration,
    /// How long nothing must have come for a whole recording before it is archived ([`SETTLE_VARIABLE`], default
    /// [`DEFAULT_SETTLE`]).
    pub settle: Duration,
    /// How often the recordings are looked at ([`PERIOD_VARIABLE`], default [`DEFAULT_PERIOD`]).
    pub period: Duration,
}

impl ArchiveSettings {
    /// Reads the settings from environment variables, through `variable` (`std::env::var` in the binary). An empty
    /// variable counts as unset.
    ///
    /// # Errors
    /// A variable without a default is unset, or one holds what its setting cannot be.
    pub fn from_environment(
        variable: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, SettingError> {
        let read = |name: &str| {
            variable(name)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let needed = |name: &'static str, expected: &str| {
            read(name).ok_or_else(|| SettingError {
                variable: name,
                value: String::new(),
                expected: expected.to_owned(),
            })
        };
        let plain = |name: &'static str, value: String, also: &str| {
            let allowed = |character: char| {
                character.is_ascii_alphanumeric()
                    || PLAIN_CHARACTERS.contains(character)
                    || also.contains(character)
            };
            if value.chars().all(allowed) && !value.starts_with('-') {
                Ok(value)
            } else {
                Err(SettingError {
                    variable: name,
                    value,
                    expected: format!("letters, digits and {PLAIN_CHARACTERS}{also}"),
                })
            }
        };
        let seconds = |name: &'static str, default: Duration| {
            read(name).map_or(Ok(default), |value| {
                value
                    .parse::<u32>()
                    .map(|seconds| Duration::from_secs(u64::from(seconds)))
                    .map_err(|_| SettingError {
                        variable: name,
                        value,
                        expected: "a number of seconds".to_owned(),
                    })
            })
        };
        let port = read(PORT_VARIABLE).map_or(Ok(DEFAULT_PORT), |value| {
            value
                .parse()
                .ok()
                .filter(|port| *port > 0)
                .ok_or_else(|| SettingError {
                    variable: PORT_VARIABLE,
                    value,
                    expected: "a port from 1 to 65535".to_owned(),
                })
        })?;
        Ok(Self {
            recordings: needed(DIRECTORY_VARIABLE, "the receiver's directory")?.into(),
            storage: StorageAccess {
                host: plain(HOST_VARIABLE, needed(HOST_VARIABLE, "a host name")?, "")?,
                port,
                user: plain(USER_VARIABLE, needed(USER_VARIABLE, "a user name")?, "")?,
                private_key: needed(KEY_VARIABLE, "the path of a private key")?.into(),
                known_hosts: needed(KNOWN_HOSTS_VARIABLE, "the path of a known_hosts file")?.into(),
                directory: plain(
                    STORAGE_DIRECTORY_VARIABLE,
                    read(STORAGE_DIRECTORY_VARIABLE)
                        .unwrap_or_else(|| DEFAULT_STORAGE_DIRECTORY.to_owned()),
                    "/",
                )?
                .trim_end_matches('/')
                .to_owned(),
            },
            names_directory: read(NAMES_DIRECTORY_VARIABLE).map(PathBuf::from),
            keep_local: seconds(KEEP_LOCAL_VARIABLE, DEFAULT_KEEP_LOCAL)?,
            settle: seconds(SETTLE_VARIABLE, DEFAULT_SETTLE)?,
            period: seconds(PERIOD_VARIABLE, DEFAULT_PERIOD)?,
        })
    }
}
