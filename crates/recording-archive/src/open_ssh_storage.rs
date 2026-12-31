//! [`ArchiveStorage`] over SSH, by the system's own `sftp` and `ssh` programs.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use super::archive_settings::StorageAccess;
use super::archive_storage::ArchiveStorage;
use super::sha256_digest::Sha256Digest;

/// What `ssh` and `sftp` end with when the connection could not be made, or was lost.
const CONNECTION_LOST: i32 = 255;
/// Which column of `ls -ln` is the size, and which the name.
const SIZE_COLUMN: usize = 4;
const NAME_COLUMN: usize = 8;
/// Of what a program complains of, only this many characters go in the error: the last, where it says why it ended.
const COMPLAINT_CHARACTERS: usize = 300;

/// A storage that has SFTP and the command `sha256sum`, like a Hetzner Storage Box on its port 23.
///
/// Each call is a connection of its own: there is none to look after, and none to find dead. One that no longer answers
/// is given up after a minute.
#[derive(Debug, Clone)]
pub struct OpenSshStorage {
    access: StorageAccess,
}

impl OpenSshStorage {
    /// The storage `access` leads to.
    ///
    /// # Errors
    /// The key or the `known_hosts` file is not there.
    pub fn new(access: StorageAccess) -> io::Result<Self> {
        // The uploads run from the recordings' directory.
        let access = StorageAccess {
            private_key: existing(&access.private_key)?,
            known_hosts: existing(&access.known_hosts)?,
            ..access
        };
        Ok(Self { access })
    }

    /// `program` with the options both share: this key and this storage only, nobody to ask, no other setting read.
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.args(["-F", "none", "-i"]);
        command.arg(&self.access.private_key);
        let mut known_hosts = OsString::from("UserKnownHostsFile=\"");
        known_hosts.push(&self.access.known_hosts);
        known_hosts.push("\"");
        command.arg("-o").arg(known_hosts);
        for option in [
            "LogLevel=ERROR",
            "GlobalKnownHostsFile=/dev/null",
            "StrictHostKeyChecking=yes",
            "BatchMode=yes",
            "IdentitiesOnly=yes",
            "IdentityAgent=none",
            "ForwardAgent=no",
            "ConnectTimeout=20",
            "ServerAliveInterval=15",
            "ServerAliveCountMax=4",
        ] {
            command.args(["-o", option]);
        }
        command
    }

    fn destination(&self) -> String {
        format!("{}@{}", self.access.user, self.access.host)
    }

    fn remote(&self, path: &str) -> String {
        format!("{}/{path}", self.access.directory)
    }

    /// Has `sftp` do `steps`, from the directory `from`; it stops at the first that fails.
    fn sftp(&self, from: Option<&Path>, steps: &str) -> io::Result<String> {
        let mut command = self.command("sftp");
        command
            .args(["-P", &self.access.port.to_string(), "-b", "-", "--"])
            .arg(self.destination())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(from) = from {
            command.current_dir(from);
        }
        let mut child = command.spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            // It may have ended already, and says why.
            let _ = stdin.write_all(steps.as_bytes());
        }
        said("sftp", child.wait_with_output()?)
    }

    /// Has `sftp` write `local` at `path`, by `put` or `reput`.
    fn send(&self, verb: &str, local: &Path, path: &str) -> io::Result<()> {
        // By its name alone, which has only plain characters, whatever the directories are called.
        let (Some(from), Some(name)) = (local.parent(), local.file_name().and_then(OsStr::to_str))
        else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let remote = self.remote(path);
        self.sftp(Some(from), &format!("{verb} {name} {remote}\n"))?;
        Ok(())
    }
}

impl ArchiveStorage for OpenSshStorage {
    fn length(&mut self, path: &str) -> io::Result<Option<u64>> {
        let remote = self.remote(path);
        let Some((directory, _)) = remote.rsplit_once('/') else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        // A missing file and a storage in trouble look alike when asked about the file: the directory is listed instead,
        // made first if it is not there.
        let parents = directory
            .match_indices('/')
            .filter_map(|(end, _)| directory.get(..end))
            .filter(|parent| !parent.is_empty());
        let steps: String = parents
            .chain([directory])
            .map(|directory| ["-mkdir ", directory, "\n"].concat())
            .chain([format!("ls -ln {directory}\n")])
            .collect();
        let listing = self.sftp(None, &steps)?;
        listed_length(&listing, &remote)
    }

    fn sha256(&mut self, path: &str) -> io::Result<Sha256Digest> {
        let output = self
            .command("ssh")
            .args(["-n", "-p", &self.access.port.to_string(), "--"])
            .arg(self.destination())
            .args(["sha256sum", &self.remote(path)])
            .output()?;
        let said = said("ssh", output)?;
        said.split_whitespace()
            .next()
            .and_then(Sha256Digest::from_hex)
            .ok_or_else(|| {
                io::Error::other(format!(
                    "no digest in what the storage says: {}",
                    short(&said)
                ))
            })
    }

    fn upload(&mut self, local: &Path, path: &str) -> io::Result<()> {
        self.send("put", local, path)
    }

    fn resume(&mut self, local: &Path, path: &str) -> io::Result<()> {
        self.send("reput", local, path)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        // `-l`: the plain SFTP rename, which refuses a name already taken.
        self.sftp(
            None,
            &format!("rename -l {} {}\n", self.remote(from), self.remote(to)),
        )?;
        Ok(())
    }
}

/// The length of `path` in what `ls -ln` said; `None` if it is not listed.
fn listed_length(listing: &str, path: &str) -> io::Result<Option<u64>> {
    let name_of = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
    let name = name_of(path);
    for line in listing.lines().filter(|line| !line.starts_with("sftp>")) {
        let mut columns = line.split_whitespace();
        let size = columns.nth(SIZE_COLUMN);
        let listed = columns.nth(NAME_COLUMN - SIZE_COLUMN - 1).map(name_of);
        if listed.as_ref() == Some(&name) {
            return size
                .and_then(|size| size.parse().ok())
                .map(Some)
                .ok_or_else(|| io::Error::other(format!("no size in {}", short(line))));
        }
    }
    Ok(None)
}

/// What a program wrote, if it succeeded.
fn said(program: &str, output: Output) -> io::Result<String> {
    if output.status.success() {
        return String::from_utf8(output.stdout).map_err(io::Error::other);
    }
    let kind = if output.status.code() == Some(CONNECTION_LOST) {
        io::ErrorKind::NotConnected
    } else {
        io::ErrorKind::Other
    };
    let complaint = String::from_utf8_lossy(&output.stderr);
    Err(io::Error::new(
        kind,
        format!("{program}: {}, {}", short(&complaint), output.status),
    ))
}

/// Its end, on one line, not too long.
fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let skipped = line.chars().count().saturating_sub(COMPLAINT_CHARACTERS);
    line.chars().skip(skipped).collect()
}

fn existing(path: &Path) -> io::Result<PathBuf> {
    path.canonicalize()
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "sftp> -mkdir recordings/x\nsftp> ls -ln recordings/x\n\
        -rw-r--r--    ? 1000     1000      3000000 Dec 31 06:35 recordings/x/ride.a1.ts\n\
        -rw-r--r--    ? 1000     1000          12 Dec 31  2025 recordings/x/ride.a1.ts.partial\n";

    #[test]
    fn a_listing_says_how_long_each_file_is() {
        let length = |name: &str| listed_length(LISTING, name).ok().flatten();
        assert_eq!(length("recordings/x/ride.a1.ts"), Some(3_000_000));
        assert_eq!(length("recordings/x/ride.a1.ts.partial"), Some(12));
        assert_eq!(length("recordings/x/ride"), None);
        assert_eq!(length("recordings/x/ls"), None);
        assert!(listed_length("- ? 0 0 big Dec 31 06:35 x/y", "x/y").is_err());
    }
}
