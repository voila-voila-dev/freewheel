//! Picture and sound stay together, whatever happens to the camera.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

mod support;

use studio_composition::Picture;
use studio_input::camera::{StreamOutput, StreamReader};
use studio_input::decoding::DecodedSound;
use studio_input::mpeg_ts::{Timestamp, TsReader};
use studio_input::playback::Player;
use studio_input::srt::SrtEvent;
use support::Random;

const DATAGRAM_BYTES: usize = 7 * 188;
/// Thirty pictures a second.
const MOMENT_SAMPLES: usize = 1600;
const SECOND_US: u64 = 1_000_000;
/// What `docs/technical/plans/m2.md` asks for.
const MOST_APART_US: i64 = 80_000;

/// Plays at a time the test chooses.
struct Playing {
    player: Player,
    now_us: u64,
}

impl StreamOutput for Playing {
    fn restart(&mut self) {
        self.player.restart();
    }

    fn picture(&mut self, stamp: Timestamp, picture: &mut Picture) {
        self.player.put_picture(self.now_us, stamp, picture);
    }

    fn sound(&mut self, stamp: Timestamp, sound: &DecodedSound<'_>) {
        self.player.put_sound(self.now_us, stamp, sound);
    }
}

/// Watches and listens to what is played: when it flashes, when it beeps.
#[derive(Default)]
struct Witness {
    moments: u64,
    /// For how many moments pictures have been new and dark, and the sound there and quiet.
    dark: u32,
    quiet: u32,
    flashes: Vec<i64>,
    beeps: Vec<i64>,
    new_pictures: u64,
    heard: u64,
}

impl Witness {
    fn now_us(&self) -> u64 {
        self.moments * MOMENT_SAMPLES as u64 * SECOND_US / 48_000
    }

    fn look(&mut self, player: &mut Player) {
        /// Half a second: a flash or a beep after that is a whole one.
        const LONG: u32 = 15;
        let now_us = self.now_us();
        let given = player.play(now_us, MOMENT_SAMPLES);
        let is_white = given
            .picture
            .is_some_and(|picture| picture.planes()[0].iter().all(|luma| *luma > 128));
        if is_white {
            if self.dark >= LONG {
                self.flashes.push(now_us.cast_signed());
            }
            self.dark = 0;
        } else if given.is_new {
            self.dark += 1;
        }
        let samples = given.sound.unwrap_or_default();
        match samples.iter().position(|sample| sample[0].abs() > 0.1) {
            Some(first) => {
                if self.quiet >= LONG {
                    let after_us = first as u64 * SECOND_US / 48_000;
                    self.beeps.push((now_us + after_us).cast_signed());
                }
                self.quiet = 0;
            }
            None if given.sound.is_some() => self.quiet += 1,
            None => self.quiet = 0,
        }
        self.new_pictures += u64::from(given.is_new);
        self.heard += u64::from(given.sound.is_some());
        self.moments += 1;
    }

    /// How far each flash is from the closest beep; one of the two may have been cut by an absence.
    fn apart(&self) -> Vec<i64> {
        let closest = |flash: &i64| {
            let beeps = self.beeps.iter().map(|beep| beep - flash);
            beeps.min_by_key(|apart| apart.abs())
        };
        let apart = self.flashes.iter().filter_map(closest);
        apart.filter(|apart| apart.abs() < 400_000).collect()
    }
}

/// When each datagram of a stream leaves the box: once the last unit it completes is over.
fn sending_times_us(stream: &[u8]) -> Vec<u64> {
    let mut reader = TsReader::new();
    let (mut first, mut latest) = (None, 0);
    let datagrams = stream.chunks(DATAGRAM_BYTES).map(|datagram| {
        reader.receive(datagram, &mut |unit| {
            let time = unit.shown_at.unwrap();
            latest = latest.max(time.microseconds_since(*first.get_or_insert(time)));
        });
        latest.unsigned_abs()
    });
    datagrams.collect()
}

#[test]
fn within_80_ms_after_twenty_returns_of_the_box() {
    let streams: [&[u8]; 2] = [
        include_bytes!("fixtures/flash-h264.ts"),
        include_bytes!("fixtures/flash-h265.ts"),
    ];
    for (name, stream) in ["h264", "h265"].into_iter().zip(streams) {
        let datagrams: Vec<&[u8]> = stream.chunks(DATAGRAM_BYTES).collect();
        let times = sending_times_us(stream);
        let mut random = Random(3);
        let mut reader = StreamReader::new();
        let mut witness = Witness::default();
        let mut playing = Playing {
            player: Player::new(),
            now_us: 0,
        };
        // It comes for the first time, then twenty more.
        for call in 0..21 {
            reader.receive(SrtEvent::Arrived, &mut playing);
            let began_us = playing.now_us;
            // The box begins anywhere in its stream, and comes to its end: its clock then starts again
            // from the beginning, as when its encoder restarts.
            let mut next = random.below(datagrams.len() / 2);
            let mut offset_us = times[next];
            let mut looped_us = 0;
            let lasts_us = 3 * SECOND_US + random.next() % (4 * SECOND_US);
            // One return in three is over a link that loses some.
            let is_lossy = call % 3 == 2;
            loop {
                if next == datagrams.len() {
                    looped_us += times[next - 1] - offset_us;
                    (next, offset_us) = (0, 0);
                }
                let jitter_us = random.next() % 20_000;
                let sent_us = looped_us + times[next] - offset_us;
                if sent_us > lasts_us {
                    break;
                }
                let at_us = (began_us + sent_us + jitter_us).max(playing.now_us);
                while witness.now_us() <= at_us {
                    witness.look(&mut playing.player);
                }
                playing.now_us = at_us;
                if is_lossy && random.below(60) == 0 {
                    reader.receive(SrtEvent::Lost, &mut playing);
                } else {
                    reader.receive(SrtEvent::Bytes(datagrams[next]), &mut playing);
                }
                next += 1;
            }
            reader.receive(SrtEvent::Left, &mut playing);
            // Away for up to 25 s; now and then, back before all it sent was played.
            let away_us = if call % 4 == 0 {
                100_000
            } else {
                random.next() % (25 * SECOND_US)
            };
            let back_us = playing.now_us + away_us;
            while witness.now_us() <= back_us {
                witness.look(&mut playing.player);
            }
            playing.now_us = back_us;
        }
        let apart = witness.apart();
        let worst = apart.iter().map(|apart| apart.abs()).max().unwrap();
        println!(
            "{name}: {} flashes, {} beeps, {} together, {worst} us apart at worst: {apart:?}",
            witness.flashes.len(),
            witness.beeps.len(),
            apart.len()
        );
        assert!(apart.len() >= 40, "{name}: {}", apart.len());
        assert!(worst <= MOST_APART_US, "{name}: {worst} us apart");
    }
}

/// A camera whose clock is `drift_ppm` faster than the studio's, for `minutes`.
fn drifting(drift_ppm: i64, samples_per_second: u32, minutes: u64) -> Witness {
    /// AAC's frame.
    const FRAME: u64 = 1024;
    /// Its sound comes this long after the pictures of the same time, by packets of eight frames.
    const SOUND_LATE_US: u64 = 150_000;
    let mut random = Random(9);
    let mut player = Player::new();
    let mut witness = Witness::default();
    let to_studio = |camera_us: u64| {
        let camera_us = camera_us.cast_signed();
        (camera_us - camera_us * drift_ppm / 1_000_000).cast_unsigned()
    };
    let stamp = |camera_us: u64| Timestamp::from_ticks((camera_us * 9).div_ceil(100) + 77);
    let is_on = |camera_us: u64| camera_us % SECOND_US < 100_000;
    let (mut picture_number, mut frame) = (0_u64, 0_u64);
    let mut picture = Picture::black(2, 2);
    let end_us = minutes * 60 * SECOND_US;
    loop {
        let picture_us = picture_number * SECOND_US / 30;
        let first_sample = frame * FRAME;
        let sound_us = first_sample * SECOND_US / u64::from(samples_per_second);
        let last_us = (first_sample + 8 * FRAME) * SECOND_US / u64::from(samples_per_second);
        let picture_at = to_studio(picture_us) + 40_000 + random.next() % 30_000;
        let sound_at = to_studio(last_us) + SOUND_LATE_US + random.next() % 30_000;
        let now_us = picture_at.min(sound_at);
        while witness.now_us() <= now_us {
            witness.look(&mut player);
        }
        if witness.now_us() > end_us {
            return witness;
        }
        if picture_at <= sound_at {
            picture.resize(2, 2);
            picture
                .bytes_mut()
                .fill(if is_on(picture_us) { 235 } else { 16 });
            player.put_picture(now_us, stamp(picture_us), &mut picture);
            picture_number += 1;
        } else {
            let samples: Vec<[f32; 2]> = (first_sample..first_sample + 8 * FRAME)
                .map(|sample| {
                    let at_us = sample * SECOND_US / u64::from(samples_per_second);
                    let seconds = sample as f64 / f64::from(samples_per_second);
                    let tone = (seconds * 1000.0 * core::f64::consts::TAU).cos() * 0.5;
                    [if is_on(at_us) { tone as f32 } else { 0.0 }; 2]
                })
                .collect();
            let sound = DecodedSound {
                time_us: 0,
                samples_per_second,
                samples: &samples,
            };
            player.put_sound(now_us, stamp(sound_us), &sound);
            frame += 8;
        }
    }
}

#[test]
fn a_clock_that_drifts_is_followed_without_a_hole() {
    // Ten times what quartz clocks differ by, to see it in minutes.
    for (drift_ppm, samples_per_second) in [(1000, 48_000), (-1000, 48_000), (600, 44_100)] {
        let minutes = 4;
        let witness = drifting(drift_ppm, samples_per_second, minutes);
        let apart = witness.apart();
        let worst = apart.iter().map(|apart| apart.abs()).max().unwrap();
        let (least, most) = (apart.iter().min().unwrap(), apart.iter().max().unwrap());
        let silent = witness.moments - witness.heard;
        let still = witness.moments - witness.new_pictures;
        println!(
            "{drift_ppm} ppm, {samples_per_second} Hz: {} together, from {least} to {most} us, {still} moments without a new picture, {silent} without sound",
            apart.len()
        );
        assert!(apart.len() as u64 >= minutes * 60 - 5, "{}", apart.len());
        assert!(worst <= MOST_APART_US, "{worst} us apart");
        // The time to begin, and two clocks that differ: seven pictures at most.
        assert!(silent < 30, "{silent}");
        assert!(still < 40, "{still}");
        // Neither ever later nor ever closer to being too late.
        let settled = witness.flashes.iter().enumerate().skip(60);
        let delays: Vec<i64> = settled
            .map(|(second, flash)| {
                let camera_us = i64::try_from(second as u64 * SECOND_US).unwrap();
                flash - (camera_us - camera_us * drift_ppm / 1_000_000)
            })
            .collect();
        let spread = delays.iter().max().unwrap() - delays.iter().min().unwrap();
        assert!(spread < 100_000, "{spread} us between delays");
    }
}

#[test]
fn a_tone_is_played_without_a_click() {
    const HZ: f64 = 440.0;
    for samples_per_second in [44_100_u32, 48_000] {
        let mut player = Player::new();
        let mut heard: Vec<f32> = Vec::new();
        let mut frame = 0_u64;
        for moment in 0..1800_u64 {
            let now_us = moment * SECOND_US / 30;
            // The camera's clock is a thousandth faster.
            while frame * 1024 * 999_000 / u64::from(samples_per_second) <= now_us {
                let first = frame * 1024;
                let samples: Vec<[f32; 2]> = (first..first + 1024)
                    .map(|at| at as f64 / f64::from(samples_per_second))
                    .map(|at| [(at * HZ * core::f64::consts::TAU).sin() as f32 * 0.5; 2])
                    .collect();
                let sound = DecodedSound {
                    time_us: 0,
                    samples_per_second,
                    samples: &samples,
                };
                let ticks = first * 90_000 / u64::from(samples_per_second);
                player.put_sound(now_us, Timestamp::from_ticks(ticks), &sound);
                frame += 1;
            }
            let given = player.play(now_us, MOMENT_SAMPLES);
            heard.extend(given.sound.unwrap_or_default().iter().map(|both| both[0]));
        }
        assert!(heard.len() > 1780 * MOMENT_SAMPLES, "{}", heard.len());
        // Each sample of a pure tone follows from the two before it.
        let turn = 2.0 * (HZ * core::f64::consts::TAU / 48_000.0).cos() as f32;
        let worst = heard[MOMENT_SAMPLES..]
            .windows(3)
            .map(|three| (three[2] - turn * three[1] + three[0]).abs())
            .fold(0.0, f32::max);
        println!("{samples_per_second} Hz: {worst} off at worst");
        assert!(worst < 0.000_5, "{samples_per_second} Hz: {worst}");
    }
}
