//! A camera on its threads, called over the machine's own network, in real time.

#![allow(clippy::unwrap_used)]

mod support;

use std::net::UdpSocket;
use std::time::{Duration, Instant};

use studio_input::camera::CameraInput;
use studio_input::srt::{Passphrase, Secret, SrtSettings};
use support::{LATENCY, MILLISECOND, TestCaller};

const SECRET: &str = "a long secret";
const DATAGRAM_BYTES: usize = 7 * 188;
const STREAM: &[u8] = include_bytes!("fixtures/flash-h264.ts");
const STREAM_LASTS: Duration = Duration::from_secs(5);

/// A caller on a real socket.
struct Box {
    socket: UdpSocket,
    caller: TestCaller,
    began: Instant,
}

impl Box {
    fn call(camera: &UdpSocket) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.connect(camera.local_addr().unwrap()).unwrap();
        socket.set_read_timeout(Some(MILLISECOND)).unwrap();
        let mut caller = TestCaller::new(5000, Some(SECRET), 0);
        caller.call(Duration::ZERO);
        Self {
            socket,
            caller,
            began: Instant::now(),
        }
    }

    fn step(&mut self) {
        for datagram in self.caller.wake(self.began.elapsed()) {
            self.socket.send(&datagram).unwrap();
        }
        let mut buffer = [0; 2048];
        if let Ok(length) = self.socket.recv(&mut buffer) {
            self.caller.receive(self.began.elapsed(), &buffer[..length]);
        }
    }

    /// Sends `datagrams` evenly over `lasts`; `look` is called all along.
    fn stream(&mut self, datagrams: &[&[u8]], lasts: Duration, look: &mut dyn FnMut()) {
        let began = Instant::now();
        for (index, datagram) in datagrams.iter().enumerate() {
            let due =
                lasts * u32::try_from(index).unwrap() / u32::try_from(datagrams.len()).unwrap();
            while began.elapsed() < due {
                self.step();
                look();
            }
            self.caller.send(self.began.elapsed(), datagram);
        }
    }
}

/// Plays the camera as the studio does, and counts what it gives.
struct Studio<'a> {
    camera: &'a CameraInput,
    began: Instant,
    moments: u32,
    new_pictures: u32,
    heard: u32,
}

impl Studio<'_> {
    fn look(&mut self) {
        while self.began.elapsed() >= Duration::from_secs(1) * self.moments / 30 {
            let now_us = u64::from(self.moments) * 1_000_000 / 30;
            let mut player = self.camera.player();
            let given = player.play(now_us, 1600);
            self.new_pictures += u32::from(given.is_new);
            self.heard += u32::from(given.sound.is_some());
            self.moments += 1;
        }
    }
}

#[test]
fn it_plays_what_it_receives_and_stops_at_once() {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let near = socket.try_clone().unwrap();
    let settings = SrtSettings {
        passphrase: Passphrase::new(SECRET),
        latency: LATENCY,
    };
    let began = Instant::now();
    let camera = CameraInput::start(socket, &settings, Secret::known([5; 32]), began).unwrap();
    let mut studio = Studio {
        camera: &camera,
        began,
        moments: 0,
        new_pictures: 0,
        heard: 0,
    };
    let datagrams: Vec<&[u8]> = STREAM.chunks(DATAGRAM_BYTES).collect();
    let mut caller = Box::call(&near);
    while !caller.caller.is_in() {
        caller.step();
        assert!(began.elapsed() < Duration::from_secs(5));
    }
    caller.stream(&datagrams, STREAM_LASTS, &mut || studio.look());
    // Half a second is held by SRT, and a little more by the player.
    assert!(studio.new_pictures > 100, "{}", studio.new_pictures);
    assert!(studio.heard > 100, "{}", studio.heard);

    let stopping = Instant::now();
    drop(camera);
    assert!(stopping.elapsed() < Duration::from_secs(2));
}
