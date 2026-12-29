//! A connection to a platform, encrypted or not, that never blocks once open.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};

use super::{Problem, Trust};
use crate::rtmp::Address;

/// How long each of a platform's addresses has to answer.
const ANSWER_WITHIN: Duration = Duration::from_secs(5);

pub enum Connection {
    Clear(TcpStream),
    Encrypted(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Connection {
    pub fn open(address: &Address, trust: &Trust) -> Result<Self, Problem> {
        let socket = connect(address)?;
        let ready = socket
            .set_nodelay(true)
            .and_then(|()| socket.set_nonblocking(true));
        ready.map_err(|error| Problem::Unreachable(error.to_string()))?;
        if !address.encrypted {
            return Ok(Self::Clear(socket));
        }
        let name = ServerName::try_from(address.host.clone())
            .map_err(|error| Problem::NotTrusted(error.to_string()))?;
        let session = ClientConnection::new(trust.config(), name)
            .map_err(|error| Problem::NotTrusted(error.to_string()))?;
        Ok(Self::Encrypted(Box::new(StreamOwned::new(session, socket))))
    }

    /// What came, written into `buffer`; `None` when nothing did.
    pub fn read(&mut self, buffer: &mut [u8]) -> Result<Option<usize>, Problem> {
        let read = match self {
            Self::Clear(socket) => socket.read(buffer),
            Self::Encrypted(stream) => stream.read(buffer),
        };
        match unless_blocked(read)? {
            Some(0) => Err(Problem::Cut("closed by the platform".to_owned())),
            read => Ok(read),
        }
    }

    /// How much of `bytes` was taken; `None` when nothing can be for now.
    pub fn write(&mut self, bytes: &[u8]) -> Result<Option<usize>, Problem> {
        unless_blocked(match self {
            Self::Clear(socket) => socket.write(bytes),
            Self::Encrypted(stream) => stream.write(bytes),
        })
    }

    /// Pushes out what encryption still holds; false while some of it cannot go.
    pub fn flush(&mut self) -> Result<bool, Problem> {
        let Self::Encrypted(stream) = self else {
            return Ok(true);
        };
        Ok(unless_blocked(stream.flush())?.is_some())
    }

    /// Says goodbye, as far as it goes at once.
    pub fn close(&mut self) {
        if let Self::Encrypted(stream) = self {
            stream.conn.send_close_notify();
            let _ = stream.flush();
        }
    }
}

fn connect(address: &Address) -> Result<TcpStream, Problem> {
    let places = (address.host.as_str(), address.port)
        .to_socket_addrs()
        .map_err(|error| Problem::UnknownHost(error.to_string()))?;
    let mut last = Problem::UnknownHost("no address".to_owned());
    for place in places {
        match TcpStream::connect_timeout(&place, ANSWER_WITHIN) {
            Ok(socket) => return Ok(socket),
            Err(error) => last = Problem::Unreachable(error.to_string()),
        }
    }
    Err(last)
}

fn unless_blocked<T>(result: io::Result<T>) -> Result<Option<T>, Problem> {
    match result {
        Ok(done) => Ok(Some(done)),
        Err(error) => match error.kind() {
            ErrorKind::WouldBlock | ErrorKind::Interrupted => Ok(None),
            // How the TLS library says that what came is not what it should be.
            ErrorKind::InvalidData => Err(Problem::NotTrusted(error.to_string())),
            _ => Err(Problem::Cut(error.to_string())),
        },
    }
}
