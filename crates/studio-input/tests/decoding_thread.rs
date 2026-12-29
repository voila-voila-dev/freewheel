//! Decoding that panics or gets stuck never stops the camera.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use studio_composition::Picture;
use studio_input::camera::{DecodingThread, StreamOutput};
use studio_input::decoding::DecodedSound;
use studio_input::mpeg_ts::Timestamp;
use studio_input::srt::SrtEvent;

const STREAM: &[u8] = include_bytes!("fixtures/flash-h264.ts");
const DATAGRAM_BYTES: usize = 7 * 188;
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trouble {
    Stuck,
    Panic,
}

/// The first picture ever is where the trouble happens; those after are counted.
struct Output {
    trouble: Trouble,
    pictures: Arc<AtomicU32>,
    restarts: Arc<AtomicU32>,
}

impl StreamOutput for Output {
    fn restart(&mut self) {
        self.restarts.fetch_add(1, Ordering::SeqCst);
    }

    fn picture(&mut self, _: Timestamp, _: &mut Picture) {
        if self.pictures.fetch_add(1, Ordering::SeqCst) == 0 {
            assert!(self.trouble == Trouble::Stuck, "a panic, as asked");
            loop {
                thread::park();
            }
        }
    }

    fn sound(&mut self, _: Timestamp, _: &DecodedSound<'_>) {}
}

fn start(trouble: Trouble) -> (DecodingThread, Arc<AtomicU32>, Arc<AtomicU32>) {
    let pictures = Arc::new(AtomicU32::new(0));
    let restarts = Arc::new(AtomicU32::new(0));
    let decoding = DecodingThread::start({
        let (pictures, restarts) = (Arc::clone(&pictures), Arc::clone(&restarts));
        move || {
            Box::new(Output {
                trouble,
                pictures: Arc::clone(&pictures),
                restarts: Arc::clone(&restarts),
            })
        }
    });
    (decoding.unwrap(), pictures, restarts)
}

fn wait_for(count: &AtomicU32, least: u32) {
    let began = Instant::now();
    while count.load(Ordering::SeqCst) < least {
        assert!(began.elapsed() < PATIENCE, "{count:?} of {least}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn another_thread_takes_over_from_one_that_is_stuck() {
    let (mut decoding, pictures, restarts) = start(Trouble::Stuck);
    let mut now = Instant::now();
    decoding.receive(now, SrtEvent::Arrived);
    for datagram in STREAM.chunks(DATAGRAM_BYTES) {
        decoding.receive(now, SrtEvent::Bytes(datagram));
    }
    wait_for(&pictures, 1);
    // 5000 datagrams a millisecond apart: there is no room for the last ones, but nobody waits.
    let began = Instant::now();
    for _ in 0..5000 {
        now += Duration::from_millis(1);
        decoding.receive(now, SrtEvent::Lost);
    }
    assert!(began.elapsed() < Duration::from_secs(1));
    assert_eq!(restarts.load(Ordering::SeqCst), 1);
    assert_eq!(pictures.load(Ordering::SeqCst), 1);

    now += Duration::from_secs(5);
    for datagram in STREAM.chunks(DATAGRAM_BYTES) {
        now += Duration::from_millis(1);
        decoding.receive(now, SrtEvent::Bytes(datagram));
    }
    decoding.receive(now, SrtEvent::Left);
    wait_for(&restarts, 2);
    wait_for(&pictures, 100);
}

#[test]
fn a_panic_costs_the_pictures_until_the_next_keyframe() {
    let (mut decoding, pictures, restarts) = start(Trouble::Panic);
    let now = Instant::now();
    decoding.receive(now, SrtEvent::Arrived);
    for datagram in STREAM.chunks(DATAGRAM_BYTES) {
        decoding.receive(now, SrtEvent::Bytes(datagram));
    }
    decoding.receive(now, SrtEvent::Left);
    // Five seconds, a keyframe each: the first second is lost.
    wait_for(&pictures, 1 + 4 * 30 - 1);
    assert_eq!(restarts.load(Ordering::SeqCst), 1);
}
