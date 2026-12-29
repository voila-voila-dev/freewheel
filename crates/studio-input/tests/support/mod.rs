//! What the tests share: random numbers, and an SRT caller on a simulated network and clock.

#![allow(dead_code, clippy::unwrap_used)]

use core::num::NonZeroU32;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use broadcast_core::Profile;
use srt_runtime::arq::ArqBounds;
use srt_runtime::handshake_sm::{ConnectionNonce, CryptoConfig, KeySeed};
use srt_runtime::link::{CallerParams, Link, LinkCadence, LinkSetup, LinkTimers};
use srt_runtime::packet::{ControlPacket, EncryptionField, SrtPacket};
use srt_runtime::{CallerHandshake, HandshakeConfig, HandshakeOutput};
use studio_input::srt::{Passphrase, Secret, SrtEvent, SrtListener, SrtOutput, SrtSettings};

pub const LATENCY: Duration = Duration::from_millis(500);
pub const MILLISECOND: Duration = Duration::from_millis(1);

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

/// What the listener told, kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    Arrived,
    Bytes(Vec<u8>),
    Lost,
    Left,
}

#[derive(Debug, Default)]
pub struct Heard {
    pub told: Vec<Told>,
    pub sent: Vec<(Vec<u8>, SocketAddr)>,
}

impl SrtOutput for Heard {
    fn send(&mut self, datagram: &[u8], to: SocketAddr) {
        self.sent.push((datagram.to_vec(), to));
    }

    fn tell(&mut self, event: SrtEvent<'_>) {
        self.told.push(match event {
            SrtEvent::Arrived => Told::Arrived,
            SrtEvent::Bytes(bytes) => Told::Bytes(bytes.to_vec()),
            SrtEvent::Lost => Told::Lost,
            SrtEvent::Left => Told::Left,
        });
    }
}

/// Datagrams on their way, by when they arrive.
#[derive(Default)]
struct Wire {
    under_way: BTreeMap<(Duration, u64), Vec<u8>>,
    count: u64,
}

impl Wire {
    fn put(&mut self, now: Duration, datagram: Vec<u8>, network: &mut Network) {
        if network.random.below(100) < network.loss_percent {
            return;
        }
        // 20 to 35 ms: some overtake others.
        let delay = Duration::from_millis(20 + network.random.below(16) as u64);
        self.count += 1;
        self.under_way.insert((now + delay, self.count), datagram);
    }

    fn arrived(&mut self, now: Duration) -> Vec<Vec<u8>> {
        let later = self.under_way.split_off(&(now, u64::MAX));
        core::mem::replace(&mut self.under_way, later)
            .into_values()
            .collect()
    }
}

struct Network {
    random: Random,
    /// In each direction.
    loss_percent: usize,
}

/// Somebody who calls, over a network of their own.
pub struct TestCaller {
    pub address: SocketAddr,
    params: CallerParams,
    handshake: CallerHandshake,
    called_at: Duration,
    link: Option<Link>,
    sent: Vec<Vec<u8>>,
    to_listener: Wire,
    to_caller: Wire,
    network: Network,
    /// Nothing leaves it any more: it lost its network, or its power.
    pub cut: bool,
    /// Nothing reaches it.
    pub deaf: bool,
}

impl TestCaller {
    pub fn new(port: u16, passphrase: Option<&str>, loss_percent: usize) -> Self {
        let seed = vec![u8::try_from(port % 251).unwrap(); 32];
        let mut handshake = HandshakeConfig::for_profile(Profile::Server).with_latency(LATENCY);
        handshake.retransmit_after = Duration::from_millis(250);
        handshake.initial_seq_number = 1_000;
        if let Some(passphrase) = passphrase {
            let seed = KeySeed::new(seed.clone()).unwrap();
            let crypto = CryptoConfig::new(passphrase.as_bytes().to_vec(), seed).unwrap();
            handshake = handshake
                .with_encryption_field(EncryptionField::Aes256)
                .with_crypto(Some(crypto));
        }
        let timers = LinkTimers {
            cadence: LinkCadence {
                handshake_retransmit: Duration::from_millis(250),
                keepalive: Duration::from_secs(1),
                km_resend: Duration::from_millis(500),
                kmreq_min_interval: Duration::from_millis(100),
            },
            handshake_timeout: Duration::from_secs(10),
            read_idle: Duration::from_secs(30),
        };
        let id = u32::from(port);
        let nonce = ConnectionNonce::new([seed[0]; 16]);
        Self {
            address: SocketAddr::from(([127, 0, 0, 1], port)),
            handshake: CallerHandshake::new(id, handshake.clone(), nonce),
            params: CallerParams::new(
                handshake,
                id,
                1_000,
                timers,
                ArqBounds::for_profile(Profile::Server),
                seed,
                NonZeroU32::new(1000).unwrap(),
            ),
            called_at: Duration::ZERO,
            link: None,
            sent: Vec::new(),
            to_listener: Wire::default(),
            to_caller: Wire::default(),
            network: Network {
                random: Random(u64::from(port)),
                loss_percent,
            },
            cut: false,
            deaf: false,
        }
    }

    pub fn is_in(&self) -> bool {
        self.link.is_some()
    }

    pub fn call(&mut self, now: Duration) {
        self.called_at = now;
        self.sent.push(self.handshake.start().unwrap());
    }

    pub fn send(&mut self, now: Duration, bytes: &[u8]) {
        self.link.as_mut().unwrap().send(bytes, time(now));
    }

    /// Copies of the datagrams it has on their way.
    pub fn on_the_way(&self) -> Vec<Vec<u8>> {
        self.to_listener.under_way.values().cloned().collect()
    }

    pub fn hang_up(&mut self, now: Duration) {
        let goodbye = self.link.as_ref().unwrap().shutdown_datagram(time(now));
        self.to_listener.under_way.insert(
            (now + Duration::from_millis(40), u64::MAX),
            goodbye.unwrap(),
        );
    }

    pub fn receive(&mut self, now: Duration, datagram: &[u8]) {
        if let Some(link) = &mut self.link {
            let _ = link.on_datagram(datagram, time(now));
            return;
        }
        self.handshake
            .set_elapsed(now.saturating_sub(self.called_at));
        for output in self.handshake.feed_bytes(datagram).unwrap_or_default() {
            match output {
                HandshakeOutput::Send(datagram) => self.sent.push(datagram),
                HandshakeOutput::Connected(terms) => {
                    let Ok(SrtPacket::Control(ControlPacket::Handshake(answer))) =
                        SrtPacket::parse(datagram)
                    else {
                        unreachable!("only a handshake lets in")
                    };
                    let setup = LinkSetup::new(terms, answer.initial_seq_number, 0)
                        .with_arrival(now.saturating_sub(self.called_at), answer.timestamp.value());
                    let mut link = Link::new(time(self.called_at), &setup, &self.params);
                    link.start_idle_clock(time(now));
                    self.link = Some(link);
                }
                _ => {}
            }
        }
    }

    /// Does what a millisecond asks for, and gives what leaves.
    pub fn wake(&mut self, now: Duration) -> Vec<Vec<u8>> {
        if let Some(link) = &mut self.link {
            let _ = link.poll(time(now));
            let _ = link.poll_io(time(now), &mut self.sent);
        } else {
            self.handshake
                .set_elapsed(now.saturating_sub(self.called_at));
            for output in self.handshake.tick(MILLISECOND) {
                if let HandshakeOutput::Send(datagram) = output {
                    self.sent.push(datagram);
                }
            }
        }
        core::mem::take(&mut self.sent)
    }
}

fn time(now: Duration) -> broadcast_core::stage::Instant {
    broadcast_core::stage::Instant::after_epoch(now)
}

/// A listener and the time, a millisecond at a time.
pub struct World {
    began: Instant,
    pub now: Duration,
    pub listener: SrtListener,
    pub heard: Heard,
}

impl World {
    pub fn new(passphrase: Option<&str>) -> Self {
        let began = Instant::now();
        let settings = SrtSettings {
            passphrase: passphrase.map(|text| Passphrase::new(text).unwrap()),
            latency: LATENCY,
        };
        Self {
            began,
            now: Duration::ZERO,
            listener: SrtListener::new(began, &settings, Secret::known([7; 32])),
            heard: Heard::default(),
        }
    }

    pub fn receive(&mut self, from: SocketAddr, datagram: &[u8]) {
        let now = self.began + self.now;
        self.listener.receive(now, from, datagram, &mut self.heard);
    }

    /// One millisecond for everybody.
    pub fn step(&mut self, callers: &mut [&mut TestCaller]) {
        self.now += MILLISECOND;
        for caller in callers.iter_mut() {
            for datagram in caller.to_caller.arrived(self.now) {
                if !caller.deaf {
                    caller.receive(self.now, &datagram);
                }
            }
            for datagram in caller.wake(self.now) {
                if !caller.cut {
                    caller
                        .to_listener
                        .put(self.now, datagram, &mut caller.network);
                }
            }
            for datagram in caller.to_listener.arrived(self.now) {
                self.receive(caller.address, &datagram);
            }
        }
        let now = self.began + self.now;
        self.listener.wake(now, &mut self.heard);
        for (datagram, to) in core::mem::take(&mut self.heard.sent) {
            if let Some(caller) = callers.iter_mut().find(|caller| caller.address == to) {
                caller
                    .to_caller
                    .put(self.now, datagram, &mut caller.network);
            }
        }
    }

    pub fn pass(&mut self, time: Duration, callers: &mut [&mut TestCaller]) {
        let end = self.now + time;
        while self.now < end {
            self.step(callers);
        }
    }

    pub fn bytes(&self) -> Vec<Vec<u8>> {
        let bytes = self.heard.told.iter().filter_map(|told| match told {
            Told::Bytes(bytes) => Some(bytes.clone()),
            _ => None,
        });
        bytes.collect()
    }

    /// What was told, but for the bytes.
    pub fn events(&self) -> Vec<Told> {
        let events = self.heard.told.iter();
        events
            .filter(|told| !matches!(told, Told::Bytes(_)))
            .cloned()
            .collect()
    }
}

/// Datagram `number` of a stream.
pub fn payload(number: u32) -> Vec<u8> {
    number.to_be_bytes().repeat(1316 / 4)
}
