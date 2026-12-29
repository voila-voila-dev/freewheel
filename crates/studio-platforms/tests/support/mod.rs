//! What the tests share: random numbers, a made-up stream, and a platform that does what it is told.

#![allow(dead_code, clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use studio_encoding::{Encoded, EncodedKind, EncodingSettings};
use studio_platforms::flv::stream_details;
use studio_platforms::rtmp::{
    AmfReader, AmfValue, AmfWriter, ChunkReader, ChunkWriter, HANDSHAKE_BYTES, Message,
    MessageKind, RTMP_VERSION, StreamKey,
};
use studio_platforms::{Target, Trust};

pub const KEY: &str = "secret-key-1234";

/// A small deterministic generator (`SplitMix64`).
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % limit.max(1) as u64).unwrap()
    }

    pub fn bytes(&mut self, length: usize) -> Vec<u8> {
        (0..length).map(|_| self.next().to_le_bytes()[0]).collect()
    }
}

/// A keyframe with its parameters, as our encoder writes it, with a picture of `bytes`.
pub fn keyframe(bytes: usize) -> Vec<u8> {
    let mut stream = vec![0, 0, 0, 1, 0x67, 100, 0, 31, 0xac];
    stream.extend_from_slice(&[0, 0, 0, 1, 0x68, 0xee, 0x3c, 0x80]);
    stream.extend_from_slice(&[0, 0, 1, 0x65]);
    stream.extend(core::iter::repeat_n(0x55, bytes));
    stream
}

/// Any other picture.
pub fn picture(bytes: usize) -> Vec<u8> {
    let mut stream = vec![0, 0, 0, 1, 0x41];
    stream.extend(core::iter::repeat_n(0x55, bytes));
    stream
}

/// Calls `take` with picture `number` of a stream at 30 a second, a keyframe every 30, and a sound.
pub fn moment(number: u64, picture_bytes: usize, mut take: impl FnMut(&Encoded)) {
    let at_us = number * 1_000_000 / 30;
    let is_keyframe = number.is_multiple_of(30);
    let bytes = if is_keyframe {
        keyframe(picture_bytes)
    } else {
        picture(picture_bytes)
    };
    take(&Encoded {
        kind: EncodedKind::Picture {
            shown_at_us: at_us,
            keyframe: is_keyframe,
        },
        decoded_at_us: at_us,
        bytes: &bytes,
    });
    take(&Encoded {
        kind: EncodedKind::Sound,
        decoded_at_us: at_us + 1_000,
        bytes: &[0x21; 100],
    });
}

pub fn target(place: SocketAddr) -> Target {
    Target {
        address: format!("rtmp://{place}/live").parse().unwrap(),
        key: StreamKey::new(KEY).unwrap(),
        trust: Trust::public().unwrap(),
        details: stream_details(&EncodingSettings {
            width: 1920,
            height: 1080,
            pictures_per_second: 30,
            picture_bps: EncodingSettings::PICTURE_BPS,
            sound_bps: EncodingSettings::SOUND_BPS,
        }),
    }
}

/// How a platform behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behaviour {
    Takes,
    /// Accepts, then never reads again.
    StopsReading,
    /// Refuses, repeating the key.
    Refuses,
}

/// A platform on this machine. Each connection it had is kept, with the messages it got.
pub struct Platform {
    pub place: SocketAddr,
    pub got: Arc<Mutex<Vec<Vec<Message>>>>,
    down: Arc<AtomicBool>,
    accepting: Option<thread::JoinHandle<()>>,
}

impl Platform {
    /// On `place`: port 0 for any free one.
    pub fn start(place: &str, behaviour: Behaviour) -> Self {
        let listener = TcpListener::bind(place).unwrap();
        listener.set_nonblocking(true).unwrap();
        let place = listener.local_addr().unwrap();
        let got = Arc::new(Mutex::new(Vec::new()));
        let down = Arc::new(AtomicBool::new(false));
        let accepting = thread::spawn({
            let (got, down) = (Arc::clone(&got), Arc::clone(&down));
            move || {
                let mut serving = Vec::new();
                while !down.load(Ordering::Relaxed) {
                    if let Ok((socket, _)) = listener.accept() {
                        let (got, down) = (Arc::clone(&got), Arc::clone(&down));
                        serving.push(thread::spawn(move || serve(socket, behaviour, &got, &down)));
                    }
                    thread::sleep(Duration::from_millis(2));
                }
                for one in serving {
                    one.join().unwrap();
                }
            }
        });
        Self {
            place,
            got,
            down,
            accepting: Some(accepting),
        }
    }

    /// Cuts every connection and takes no more.
    pub fn stop(mut self) {
        self.down.store(true, Ordering::Relaxed);
        self.accepting.take().unwrap().join().unwrap();
    }

    pub fn messages(&self, connection: usize) -> Vec<Message> {
        let got = self.got.lock().unwrap();
        got.get(connection).cloned().unwrap_or_default()
    }
}

fn serve(
    mut socket: TcpStream,
    behaviour: Behaviour,
    got: &Mutex<Vec<Vec<Message>>>,
    down: &AtomicBool,
) {
    socket.set_nonblocking(false).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_millis(5)))
        .unwrap();
    let place = {
        let mut got = got.lock().unwrap();
        got.push(Vec::new());
        got.len() - 1
    };
    let mut server = Server::default();
    let mut buffer = vec![0; 65_536];
    while !down.load(Ordering::Relaxed) {
        if server.accepted && behaviour == Behaviour::StopsReading {
            thread::sleep(Duration::from_millis(5));
            continue;
        }
        match socket.read(&mut buffer) {
            Ok(0) => return,
            Ok(length) => {
                let answer = server.receive(&buffer[..length], behaviour);
                got.lock().unwrap()[place].append(&mut server.messages);
                if socket.write_all(&answer).is_err() {
                    return;
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return,
        }
    }
}

/// The other side of the protocol, without I/O.
pub struct Server {
    hello: Vec<u8>,
    greeted: bool,
    /// Its answers do not arrive as it said them.
    pub was_damaged: bool,
    reader: ChunkReader,
    writer: ChunkWriter,
    pub messages: Vec<Message>,
    pub accepted: bool,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            hello: Vec::new(),
            greeted: false,
            was_damaged: false,
            reader: ChunkReader::new(1 << 24),
            writer: ChunkWriter::default(),
            messages: Vec::new(),
            accepted: false,
        }
    }
}

impl Server {
    /// Takes bytes, gives its answer, and keeps the messages.
    pub fn receive(&mut self, bytes: &[u8], behaviour: Behaviour) -> Vec<u8> {
        let mut out = Vec::new();
        if self.greeted {
            self.reader.receive(bytes);
        } else {
            self.hello.extend_from_slice(bytes);
            if self.hello.len() < 1 + 2 * HANDSHAKE_BYTES {
                // Its part and the echo of theirs go once, as soon as theirs is there.
                if self.hello.len() == 1 + HANDSHAKE_BYTES {
                    out.push(RTMP_VERSION);
                    out.extend_from_slice(&[7; HANDSHAKE_BYTES]);
                    out.extend_from_slice(&self.hello[1..]);
                }
                return out;
            }
            assert_eq!(self.hello[0], RTMP_VERSION);
            let echo = &self.hello[1 + HANDSHAKE_BYTES..][..HANDSHAKE_BYTES];
            assert!(self.was_damaged || *echo == [7; HANDSHAKE_BYTES]);
            self.greeted = true;
            self.reader.receive(&self.hello[1 + 2 * HANDSHAKE_BYTES..]);
        }
        while let Some(message) = self.reader.next_message().unwrap() {
            if message.kind == MessageKind::Command {
                self.answer(&message, behaviour, &mut out);
            }
            self.messages.push(message);
        }
        out
    }

    fn answer(&mut self, message: &Message, behaviour: Behaviour, out: &mut Vec<u8>) {
        let mut values = AmfReader::new(&message.body);
        let Some(AmfValue::Text(name)) = values.next() else {
            return;
        };
        let Some(AmfValue::Number(number)) = values.next() else {
            return;
        };
        let mut writer = AmfWriter::default();
        match name.as_str() {
            "connect" => {
                self.writer
                    .write(MessageKind::Window, 0, 0, &2_500_000u32.to_be_bytes(), out);
                self.writer.change_chunk_size(60_000, out);
                writer.text("_result").number(number);
                writer.null();
                status(&mut writer, "status", "NetConnection.Connect.Success", "");
            }
            "createStream" => {
                writer.text("_result").number(number).null().number(1.0);
            }
            "publish" if behaviour == Behaviour::Refuses => {
                writer.text("onStatus").number(0.0).null();
                let said = format!("{KEY} is already used\u{1b}");
                status(&mut writer, "error", "NetStream.Publish.BadName", &said);
            }
            "publish" => {
                self.accepted = true;
                writer.text("onStatus").number(0.0).null();
                status(&mut writer, "status", "NetStream.Publish.Start", "");
            }
            _ => return,
        }
        self.writer
            .write(MessageKind::Command, 0, 0, &writer.into_bytes(), out);
    }
}

pub fn status(writer: &mut AmfWriter, level: &str, code: &str, description: &str) {
    writer.begin_object();
    writer.name("level").text(level);
    writer.name("code").text(code);
    writer.name("description").text(description);
    writer.end_object();
}

/// Waits until `done`, 20 s at most.
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(20), "never: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}
