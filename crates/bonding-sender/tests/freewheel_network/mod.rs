//! A simulated network for the freewheel sender and receiver: links with a delay, a rate,
//! a queue, and an on/off switch, in simulated microseconds. Deterministic.

#![allow(dead_code)]

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::net::{Ipv4Addr, SocketAddrV4};

use bitrate_control::CapacityReport;
use bonding_protocol::freewheel::RecordingId;
use bonding_receiver::freewheel::RecordingSettings as ReceiverRecordingSettings;
use bonding_receiver::freewheel::{
    GroupHandle, IoFailure as ReceiverIoFailure, Receiver, ReceiverIo,
};
use bonding_receiver::recording::{MemoryDisk, RecordingKey, RecordingStore, StoredRecording};
use bonding_sender::freewheel::{
    IoFailure, LinkHandle, ProbeTarget, RecordingSettings, SafeRecording, Sender, SenderIo,
};
use freewheel_noise::{AuthorizedKeys, BoxKeys, Cipher, KeyPair, ServerKeys};

/// Where the receiver listens.
pub const RECEIVER: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(10, 200, 0, 1), 5_000);
const CALLER: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 7_001);
/// Payload of one SRT data packet in the lab.
pub const SRT_PACKET_BYTES: usize = 1_316;
const TICK_US: u64 = 1_000;
/// Capacity reports, once probing is on: as often as `freewheel-sender` sends them.
const REPORT_PERIOD_US: u64 = 100_000;
/// The server makes what it wrote safe this often, as its writer thread does.
const DISK_SYNC_PERIOD_US: u64 = 1_000_000;
const BITS_PER_BYTE: u64 = 8;
const MICROSECONDS_PER_SECOND: u64 = 1_000_000;
const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;
/// Downlink datagrams are digested as links 256 and up, so a direction change shows.
const DOWNLINK_DIGEST_OFFSET: usize = 256;

/// One link's behaviour, uplink (box → server); the downlink only has the delay.
#[derive(Debug, Clone, Copy)]
pub struct LinkSpec {
    /// One-way delay, in microseconds.
    pub delay_us: u64,
    /// Uplink capacity, in bit/s.
    pub rate_bps: u64,
    /// Longest queue before tail drop, in microseconds of sending.
    pub max_queue_us: u64,
}

impl LinkSpec {
    /// A link of `rate_bps` with `delay_us` one way and a 200 ms queue.
    pub const fn new(delay_us: u64, rate_bps: u64) -> Self {
        Self {
            delay_us,
            rate_bps,
            max_queue_us: 200_000,
        }
    }
}

struct SimLink {
    spec: LinkSpec,
    up: bool,
    /// Its uplink loses everything (netem's `loss 100%`); the way back still works.
    uplink_lost: bool,
    /// Its downlink loses everything; the way there still works.
    downlink_lost: bool,
    busy_until_us: u64,
    data_packets: u64,
    live_packets: u64,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Delivery {
    ToReceiver { link: usize, datagram: Vec<u8> },
    ToSender { link: usize, datagram: Vec<u8> },
}

#[derive(Default)]
struct SenderSide {
    outbox: Vec<(LinkHandle, Vec<u8>)>,
    to_caller: u64,
    /// The recording the box uploads, once there is one.
    recording: Option<Vec<u8>>,
    /// Its id, repeated; a new one is the next number.
    recording_id: u8,
}

impl SenderIo for SenderSide {
    fn open_link(&mut self, _: LinkHandle, _: Ipv4Addr) -> Result<(), IoFailure> {
        Ok(())
    }
    fn close_link(&mut self, _: LinkHandle) {}
    fn send_on_link(
        &mut self,
        link: LinkHandle,
        _: SocketAddrV4,
        datagram: &[u8],
    ) -> Result<(), IoFailure> {
        self.outbox.push((link, datagram.to_vec()));
        Ok(())
    }
    fn send_to_srt(&mut self, _: SocketAddrV4, _: &[u8]) -> Result<(), IoFailure> {
        self.to_caller += 1;
        Ok(())
    }
    fn recording(&mut self) -> Option<SafeRecording> {
        self.recording.as_ref().map(|recording| SafeRecording {
            id: RecordingId::from_bytes([self.recording_id; RecordingId::LEN]),
            bytes: recording.len() as u64,
            finished: false,
        })
    }
    fn renew_recording_id(&mut self) {
        self.recording_id += 1;
    }
    fn read_recording(&mut self, offset: u64, out: &mut [u8]) -> Result<(), IoFailure> {
        let start = usize::try_from(offset).map_err(|_| IoFailure)?;
        let bytes = self
            .recording
            .as_ref()
            .and_then(|recording| recording.get(start..start + out.len()))
            .ok_or(IoFailure)?;
        out.copy_from_slice(bytes);
        Ok(())
    }
}

#[derive(Default)]
struct ReceiverSide {
    outbox: Vec<(SocketAddrV4, Vec<u8>)>,
    delivered: Vec<u32>,
    latencies_us: Vec<u64>,
    now_us: u64,
    sent_at_us: Vec<u64>,
    group: Option<GroupHandle>,
    /// The recordings the server keeps, on a disk in memory.
    store: Option<RecordingStore<MemoryDisk>>,
    answers: VecDeque<StoredRecording>,
    /// Bytes of recordings that arrived, those it had included.
    recording_bytes_received: u64,
    /// Times the server started again: its randomness changes with it.
    restarts: u8,
}

impl ReceiverIo for ReceiverSide {
    fn send_to_link(
        &mut self,
        link: SocketAddrV4,
        datagram: &[u8],
    ) -> Result<(), ReceiverIoFailure> {
        self.outbox.push((link, datagram.to_vec()));
        Ok(())
    }
    fn open_srt(&mut self, group: GroupHandle) -> Result<(), ReceiverIoFailure> {
        self.group = Some(group);
        Ok(())
    }
    fn send_to_srt(&mut self, _: GroupHandle, datagram: &[u8]) -> Result<(), ReceiverIoFailure> {
        if let Some(word) = datagram.get(..4) {
            let mut number = [0u8; 4];
            number.copy_from_slice(word);
            let number = u32::from_be_bytes(number);
            self.delivered.push(number);
            let sent_at_us = usize::try_from(number)
                .ok()
                .and_then(|index| self.sent_at_us.get(index))
                .copied()
                .unwrap_or(self.now_us);
            self.latencies_us.push(self.now_us - sent_at_us);
        }
        Ok(())
    }
    fn close_srt(&mut self, _: GroupHandle) {}
    fn fill_random(&mut self, bytes: &mut [u8]) -> Result<(), ReceiverIoFailure> {
        bytes.fill(7 + self.restarts);
        Ok(())
    }
    fn write_recording(
        &mut self,
        key: RecordingKey,
        offset: u64,
        bytes: &[u8],
    ) -> Result<(), ReceiverIoFailure> {
        self.recording_bytes_received += bytes.len() as u64;
        // As the real server: taken once queued, whatever the disk then says.
        let store = self.store.as_mut().ok_or(ReceiverIoFailure)?;
        let _ = store.write(self.now_us, key, offset, bytes);
        Ok(())
    }
    fn open_recording(
        &mut self,
        key: RecordingKey,
        ended_bytes: Option<u64>,
    ) -> Result<(), ReceiverIoFailure> {
        let store = self.store.as_mut().ok_or(ReceiverIoFailure)?;
        self.answers
            .push_back(store.open(self.now_us, key, ended_bytes));
        Ok(())
    }
    fn next_stored_recording(&mut self) -> Option<StoredRecording> {
        self.answers.pop_front()
    }
}

/// The box, the links and the server, in simulated time.
pub struct Network {
    now_us: u64,
    links: Vec<SimLink>,
    handles: Vec<LinkHandle>,
    pub sender: Sender,
    pub receiver: Receiver,
    sender_side: SenderSide,
    receiver_side: ReceiverSide,
    in_transit: BinaryHeap<Reverse<(u64, u64, Delivery)>>,
    next_order: u64,
    sent: u32,
    next_stream_us: u64,
    /// Capacity reports taken every [`REPORT_PERIOD_US`] once probing is on, latest last.
    reports: Option<Vec<CapacityReport>>,
    next_report_us: u64,
    /// FNV-1a over every datagram either side sent, with when and on which link.
    wire_digest: u64,
    /// Each side's keys once encrypted, to restart it with them.
    box_keys: Option<BoxKeys>,
    server_keys: Option<ServerKeys>,
    /// The upload's settings once enabled, to restart either side with them.
    recording_settings: Option<RecordingSettings>,
    next_disk_sync_us: u64,
    /// Datagrams the receiver got, with their link, once [`capture_uplink`](Self::capture_uplink)
    /// is on.
    captured: Option<Vec<(usize, Vec<u8>)>>,
}

fn source(link: usize) -> Ipv4Addr {
    Ipv4Addr::new(10, u8::try_from(link + 1).unwrap_or(0), 0, 2)
}

fn source_address(link: usize) -> SocketAddrV4 {
    SocketAddrV4::new(source(link), 40_000)
}

impl Network {
    /// A sender with one link per spec, all up, and a receiver.
    pub fn new(specs: &[LinkSpec]) -> Self {
        let mut sender_side = SenderSide::default();
        let mut sender = Sender::new(0x5E55_1011, RECEIVER);
        let sources: Vec<Ipv4Addr> = (0..specs.len()).map(source).collect();
        sender.reload_sources(&sources, &mut sender_side);
        sender.open_links(&mut sender_side);
        let handles = sources
            .iter()
            .filter_map(|address| {
                sender
                    .links()
                    .find(|link| link.source == *address)
                    .map(|link| link.handle)
            })
            .collect();
        Self {
            now_us: 0,
            links: specs
                .iter()
                .map(|spec| SimLink {
                    spec: *spec,
                    up: true,
                    uplink_lost: false,
                    downlink_lost: false,
                    busy_until_us: 0,
                    data_packets: 0,
                    live_packets: 0,
                })
                .collect(),
            handles,
            sender,
            receiver: Receiver::new(),
            sender_side,
            receiver_side: ReceiverSide::default(),
            in_transit: BinaryHeap::new(),
            next_order: 0,
            sent: 0,
            next_stream_us: 0,
            reports: None,
            next_report_us: 0,
            wire_digest: FNV_OFFSET_BASIS,
            box_keys: None,
            server_keys: None,
            recording_settings: None,
            next_disk_sync_us: DISK_SYNC_PERIOD_US,
            captured: None,
        }
    }

    /// Fresh keys for a box and a server that trust each other, sealing with `cipher`.
    pub fn keys(cipher: Cipher) -> (BoxKeys, ServerKeys) {
        let (Ok(box_pair), Ok(server_pair)) = (KeyPair::generate(), KeyPair::generate()) else {
            unreachable!("the system has randomness")
        };
        let mut box_keys = BoxKeys::new(box_pair.private, server_pair.public);
        box_keys.cipher = cipher;
        let mut server_keys = ServerKeys::new(
            server_pair.private,
            AuthorizedKeys::new(vec![box_pair.public]),
        );
        server_keys.cipher = cipher;
        (box_keys, server_keys)
    }

    /// Encrypts both sides with fresh keys that trust each other (before anything runs).
    pub fn enable_encryption(&mut self, cipher: Cipher) {
        let (box_keys, server_keys) = Self::keys(cipher);
        self.enable_encryption_with(box_keys, server_keys);
    }

    /// Encrypts both sides with these keys (before anything runs).
    pub fn enable_encryption_with(&mut self, box_keys: BoxKeys, server_keys: ServerKeys) {
        self.box_keys = Some(box_keys.clone());
        self.sender.enable_encryption(box_keys);
        self.receiver.enable_encryption(server_keys.clone());
        self.server_keys = Some(server_keys);
    }

    /// The server restarts: a new receiver, with the same keys, that knows no session, nor
    /// anything of the recordings that is not in their maps.
    pub fn restart_receiver(&mut self) {
        self.receiver = Receiver::new();
        if let Some(keys) = &self.server_keys {
            self.receiver.enable_encryption(keys.clone());
        }
        if let Some(settings) = &self.recording_settings {
            self.receiver
                .enable_recording(&ReceiverRecordingSettings::new(settings.directory.clone()));
        }
        self.receiver_side.restarts += 1;
        self.receiver_side.answers.clear();
        self.receiver_side.store = self
            .receiver_side
            .store
            .take()
            .map(|store| RecordingStore::new(store.into_disk()));
    }

    /// The server's power goes and comes back: of what its disk had not synced, every other write
    /// is lost.
    pub fn cut_receiver_power(&mut self) {
        let mut survives = false;
        self.disk().power_cut(|| {
            survives = !survives;
            survives
        });
        self.restart_receiver();
    }

    /// The box restarts: a new sender, with the same keys, links and recording, in a new session.
    pub fn restart_sender(&mut self) {
        let sources: Vec<Ipv4Addr> = (0..self.links.len()).map(source).collect();
        let session_id = self.sender.session_id() + 1;
        self.sender = Sender::new(session_id, RECEIVER);
        if let Some(keys) = &self.box_keys {
            self.sender.enable_encryption(keys.clone());
        }
        if let Some(settings) = &self.recording_settings {
            self.sender.enable_recording(settings);
        }
        self.sender.reload_sources(&sources, &mut self.sender_side);
        self.sender.open_links(&mut self.sender_side);
        self.handles = self.sender.links().map(|link| link.handle).collect();
    }

    /// The server's disk (with the upload on).
    pub fn disk(&mut self) -> &mut MemoryDisk {
        self.receiver_side
            .store
            .get_or_insert_with(|| RecordingStore::new(MemoryDisk::default()))
            .disk_mut()
    }

    /// Bytes of recordings the server got so far, those sent twice included.
    pub const fn recording_bytes_received(&self) -> u64 {
        self.receiver_side.recording_bytes_received
    }

    /// The box's recording is emptied and written again: `bytes` now.
    pub fn replace_recording(&mut self, bytes: &[u8]) {
        self.sender_side.recording = Some(bytes.to_vec());
    }

    /// The server's copy of the box's current recording is marked whole.
    pub fn recording_copy_is_whole(&self) -> bool {
        self.stored_copy()
            .is_some_and(|(disk, key)| disk.is_whole(key))
    }

    /// The archive asks that the server's copy of the box's current recording, of `bytes`, leaves; the
    /// server lets it go.
    pub fn let_copy_leave(&mut self, bytes: u64) {
        let Some(key) = self.stored_copy().map(|(_, key)| *key) else {
            unreachable!("the server has a copy")
        };
        self.disk().ask_to_leave(key, bytes);
        let now_us = self.now_us;
        if let Some(store) = &mut self.receiver_side.store {
            store.remove_leaving(now_us, |key, result| {
                assert!(matches!(result, Ok(true)), "{key:?}: {result:?}");
            });
        }
    }

    /// Where the server keeps the box's current recording.
    fn stored_copy(&self) -> Option<(&MemoryDisk, &RecordingKey)> {
        let disk = self.receiver_side.store.as_ref()?.disk();
        let id = RecordingId::from_bytes([self.sender_side.recording_id; RecordingId::LEN]);
        disk.keys().find(|key| key.id == id).map(|key| (disk, key))
    }

    /// Keeps every datagram the receiver gets from now on ([`captured`](Self::captured)).
    pub fn capture_uplink(&mut self) {
        self.captured = Some(Vec::new());
    }

    /// The datagrams the receiver got since [`capture_uplink`](Self::capture_uplink), with
    /// their link.
    pub fn captured(&self) -> &[(usize, Vec<u8>)] {
        self.captured.as_deref().unwrap_or_default()
    }

    /// Hands the receiver `datagram` as if it came on `link`, now (an attacker on the path).
    pub fn inject_to_receiver(&mut self, link: usize, datagram: &[u8]) {
        self.receiver_side.now_us = self.now_us;
        self.receiver.handle_link_datagram(
            self.now_us,
            source_address(link),
            datagram,
            &mut self.receiver_side,
        );
        self.flush(self.now_us);
    }

    /// Turns the sender's capacity probing on, and takes a capacity report every 100 ms as
    /// `freewheel-sender` does (probing learns the live traffic from them).
    pub fn enable_probing(&mut self, target: ProbeTarget) {
        self.sender.enable_probing(target);
        self.reports = Some(Vec::new());
        self.next_report_us = self.now_us;
    }

    /// Turns the recording upload on, both sides; the recording starts empty
    /// ([`record`](Self::record) makes it grow).
    pub fn enable_recording(&mut self, settings: &RecordingSettings) {
        self.sender.enable_recording(settings);
        self.receiver
            .enable_recording(&ReceiverRecordingSettings::new(settings.directory.clone()));
        self.sender_side.recording = Some(Vec::new());
        self.receiver_side.store = Some(RecordingStore::new(MemoryDisk::default()));
        self.recording_settings = Some(settings.clone());
    }

    /// The box's recording grows by `bytes`.
    pub fn record(&mut self, bytes: &[u8]) {
        if let Some(recording) = &mut self.sender_side.recording {
            recording.extend_from_slice(bytes);
        }
    }

    /// The box's recording.
    pub fn recording(&self) -> &[u8] {
        self.sender_side.recording.as_deref().unwrap_or_default()
    }

    /// The server's copy of the recording.
    pub fn recording_copy(&self) -> &[u8] {
        self.stored_copy()
            .and_then(|(disk, key)| disk.copy(key))
            .unwrap_or_default()
    }

    /// The latest capacity report once probing is on (all zero before).
    pub fn last_report(&self) -> CapacityReport {
        self.reports
            .as_ref()
            .and_then(|reports| reports.last().copied())
            .unwrap_or_default()
    }

    /// Runs for `duration_us`, the SRT caller sending `stream_bps` in 1316-byte packets.
    pub fn run(&mut self, duration_us: u64, stream_bps: u64) {
        let interval_us = (SRT_PACKET_BYTES as u64 * BITS_PER_BYTE * MICROSECONDS_PER_SECOND)
            .checked_div(stream_bps)
            .unwrap_or(u64::MAX);
        let end_us = self.now_us + duration_us;
        if self.next_stream_us < self.now_us
            || self.next_stream_us > self.now_us.saturating_add(interval_us)
        {
            self.next_stream_us = self.now_us;
        }
        while self.now_us < end_us {
            let tick_end_us = self.now_us + TICK_US;
            while let Some(Reverse((at_us, _, _))) = self.in_transit.peek() {
                if *at_us > tick_end_us {
                    break;
                }
                let Some(Reverse((at_us, _, delivery))) = self.in_transit.pop() else {
                    break;
                };
                self.deliver(at_us, delivery);
            }
            while stream_bps > 0 && self.next_stream_us < tick_end_us {
                let at_us = self.next_stream_us;
                let mut packet = vec![0u8; SRT_PACKET_BYTES];
                packet[..4].copy_from_slice(&self.sent.to_be_bytes());
                self.sent += 1;
                self.receiver_side.sent_at_us.push(at_us);
                self.sender
                    .handle_srt_datagram(at_us, CALLER, &packet, &mut self.sender_side);
                self.flush(at_us);
                self.next_stream_us = self.next_stream_us.saturating_add(interval_us);
            }
            self.now_us = tick_end_us;
            if let Some(reports) = &mut self.reports
                && self.now_us >= self.next_report_us
            {
                reports.push(self.sender.capacity_report(self.now_us));
                self.next_report_us = self.now_us + REPORT_PERIOD_US;
            }
            self.receiver_side.now_us = self.now_us;
            if self.now_us >= self.next_disk_sync_us {
                self.next_disk_sync_us = self.now_us + DISK_SYNC_PERIOD_US;
                if let Some(store) = &mut self.receiver_side.store {
                    store.sync(self.now_us, |_, _| {});
                }
            }
            self.sender.housekeeping(self.now_us, &mut self.sender_side);
            self.receiver
                .housekeeping(self.now_us, &mut self.receiver_side);
            self.flush(self.now_us);
        }
    }

    /// The simulated clock, in microseconds.
    pub const fn now_us(&self) -> u64 {
        self.now_us
    }

    /// Cuts or restores a link, both ways.
    pub fn set_up(&mut self, link: usize, up: bool) {
        if let Some(sim) = self.links.get_mut(link) {
            sim.up = up;
        }
    }

    /// Makes a link's uplink lose everything sent on it, or stop losing; its way back works.
    pub fn set_uplink_lost(&mut self, link: usize, lost: bool) {
        if let Some(sim) = self.links.get_mut(link) {
            sim.uplink_lost = lost;
        }
    }

    /// Makes a link's downlink lose everything sent on it, or stop losing; its way there works.
    pub fn set_downlink_lost(&mut self, link: usize, lost: bool) {
        if let Some(sim) = self.links.get_mut(link) {
            sim.downlink_lost = lost;
        }
    }

    /// Changes a link's uplink rate.
    pub fn set_rate(&mut self, link: usize, rate_bps: u64) {
        if let Some(sim) = self.links.get_mut(link) {
            sim.spec.rate_bps = rate_bps;
        }
    }

    /// Data packets each link carried so far (and resets the counts).
    pub fn take_data_counts(&mut self) -> Vec<u64> {
        self.links
            .iter_mut()
            .map(|link| std::mem::take(&mut link.data_packets))
            .collect()
    }

    /// Live data packets each link carried so far (and resets the counts).
    pub fn take_live_counts(&mut self) -> Vec<u64> {
        self.links
            .iter_mut()
            .map(|link| std::mem::take(&mut link.live_packets))
            .collect()
    }

    /// SRT packets the caller sent so far.
    pub const fn sent(&self) -> u32 {
        self.sent
    }

    /// SRT packet numbers delivered to the listener, in arrival order.
    pub fn delivered(&self) -> &[u32] {
        &self.receiver_side.delivered
    }

    /// Latency of each delivered SRT packet (caller to listener), in microseconds, and resets
    /// the list.
    pub fn take_latencies_us(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.receiver_side.latencies_us)
    }

    /// Changes a link's queue, in microseconds of sending.
    pub fn set_max_queue_us(&mut self, link: usize, max_queue_us: u64) {
        if let Some(sim) = self.links.get_mut(link) {
            sim.spec.max_queue_us = max_queue_us;
        }
    }

    /// Datagrams the receiver sent back to the caller.
    pub const fn to_caller(&self) -> u64 {
        self.sender_side.to_caller
    }

    /// Whether the sender may use the link now.
    pub fn usable(&self, link: usize) -> bool {
        let handle = self.handles.get(link).copied();
        self.sender
            .links()
            .find(|status| Some(status.handle) == handle)
            .is_some_and(|status| status.usable)
    }

    /// The SRT listener answers: one datagram back towards the caller.
    pub fn srt_answer(&mut self) {
        if let Some(group) = self.receiver_side.group {
            self.receiver.handle_srt_datagram(
                self.now_us,
                group,
                &[0x80, 0x02, 0, 0],
                &mut self.receiver_side,
            );
            self.flush(self.now_us);
        }
    }

    fn deliver(&mut self, at_us: u64, delivery: Delivery) {
        match delivery {
            Delivery::ToReceiver { link, datagram } => {
                if let Some(captured) = &mut self.captured {
                    captured.push((link, datagram.clone()));
                }
                self.receiver_side.now_us = at_us;
                self.receiver.handle_link_datagram(
                    at_us,
                    source_address(link),
                    &datagram,
                    &mut self.receiver_side,
                );
            }
            Delivery::ToSender { link, datagram } => {
                if let Some(handle) = self.handles.get(link).copied() {
                    self.sender.handle_link_datagram(
                        at_us,
                        handle,
                        &datagram,
                        &mut self.sender_side,
                    );
                }
            }
        }
        self.flush(at_us);
    }

    /// A digest of every datagram either side sent so far, with when and on which link: two
    /// runs that send the same bytes at the same times on the same links have the same one.
    pub const fn wire_digest(&self) -> u64 {
        self.wire_digest
    }

    fn digest(&mut self, now_us: u64, link: usize, datagram: &[u8]) {
        let link = u64::try_from(link).unwrap_or(u64::MAX);
        for byte in now_us
            .to_be_bytes()
            .iter()
            .chain(&link.to_be_bytes())
            .chain(datagram)
        {
            self.wire_digest = (self.wire_digest ^ u64::from(*byte)).wrapping_mul(FNV_PRIME);
        }
    }

    /// Puts what both sides sent on the wire.
    fn flush(&mut self, now_us: u64) {
        for (handle, datagram) in std::mem::take(&mut self.sender_side.outbox) {
            let Some(link) = self.handles.iter().position(|h| *h == handle) else {
                continue;
            };
            self.digest(now_us, link, &datagram);
            let Some(sim) = self.links.get_mut(link) else {
                continue;
            };
            if !sim.up || sim.uplink_lost {
                continue;
            }
            let start_us = sim.busy_until_us.max(now_us);
            if start_us - now_us > sim.spec.max_queue_us {
                continue;
            }
            let serialisation_us = datagram.len() as u64 * BITS_PER_BYTE * MICROSECONDS_PER_SECOND
                / sim.spec.rate_bps.max(1);
            sim.busy_until_us = start_us + serialisation_us;
            if datagram.get(1) == Some(&0x01) {
                sim.data_packets += 1;
                if datagram.get(3) == Some(&0x01) {
                    sim.live_packets += 1;
                }
            }
            let at_us = sim.busy_until_us + sim.spec.delay_us;
            self.schedule(at_us, Delivery::ToReceiver { link, datagram });
        }
        for (address, datagram) in std::mem::take(&mut self.receiver_side.outbox) {
            let Some(link) = (0..self.links.len()).find(|k| source_address(*k) == address) else {
                continue;
            };
            self.digest(now_us, link + DOWNLINK_DIGEST_OFFSET, &datagram);
            let Some(sim) = self.links.get(link) else {
                continue;
            };
            if !sim.up || sim.downlink_lost {
                continue;
            }
            let at_us = now_us + sim.spec.delay_us;
            self.schedule(at_us, Delivery::ToSender { link, datagram });
        }
    }

    fn schedule(&mut self, at_us: u64, delivery: Delivery) {
        self.next_order += 1;
        self.in_transit
            .push(Reverse((at_us, self.next_order, delivery)));
    }
}
