//! Plays a camera that flashes and beeps every second, and says how far apart it shows the one and
//! lets the other be heard (`labs/camera/run.sh`).
//!
//! `play_camera <listen address> [passphrase]`, until killed. `together <milliseconds>` is a flash and
//! its beep, positive if the beep is the later one.

use std::error::Error;
use std::net::UdpSocket;
use std::thread;
use std::time::{Duration, Instant};

use studio_input::camera::CameraInput;
use studio_input::srt::{Passphrase, Secret, SrtSettings, USUAL_LATENCY};

const SAMPLES_PER_MOMENT: usize = 1600;
const MOMENTS_PER_SECOND: u64 = 30;
/// A flash or a beep is a whole one after this many moments without.
const LONG: u32 = 12;
/// Further apart, one of the two was cut by an absence.
const MOST_APART_MS: i64 = 400;
const LOUD: f32 = 0.1;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let address = arguments
        .next()
        .ok_or("play_camera <listen address> [passphrase]")?;
    let passphrase = arguments
        .next()
        .map(|text| Passphrase::new(&text).ok_or("a passphrase has 10 to 79 bytes"))
        .transpose()?;
    let settings = SrtSettings {
        passphrase,
        latency: USUAL_LATENCY,
    };
    let began = Instant::now();
    let socket = UdpSocket::bind(address)?;
    let camera = CameraInput::start(socket, &settings, Secret::random()?, began)?;

    let (mut dark, mut quiet) = (0, 0);
    let (mut flash_ms, mut beep_ms): (Option<i64>, Option<i64>) = (None, None);
    let mut is_away = true;
    for number in 0_u64.. {
        let due =
            Duration::from_secs(1) * u32::try_from(number)? / u32::try_from(MOMENTS_PER_SECOND)?;
        thread::sleep(due.saturating_sub(began.elapsed()));
        let now_us = u64::try_from(due.as_micros())?;
        let mut player = camera.player();
        let given = player.play(now_us, SAMPLES_PER_MOMENT);
        let shown_ms = i64::try_from(now_us / 1000)?;
        let middle = given.picture.and_then(|picture| {
            let [luma, ..] = picture.planes();
            luma.get(luma.len() / 2).copied()
        });
        if middle.is_some_and(|luma| luma > 128) {
            if dark >= LONG {
                flash_ms = Some(shown_ms);
            }
            dark = 0;
        } else if given.is_new {
            dark += 1;
        }
        let samples = given.sound.unwrap_or_default();
        if let Some(first) = samples.iter().position(|[left, _]| left.abs() > LOUD) {
            if quiet >= LONG {
                beep_ms = Some(shown_ms + i64::try_from(first / 48)?);
            }
            quiet = 0;
        } else if given.sound.is_some() {
            quiet += 1;
        } else {
            quiet = 0;
        }
        if is_away == given.is_new && given.sound.is_some() == given.is_new {
            is_away = !given.is_new;
            println!("{shown_ms} {}", if is_away { "away" } else { "there" });
        }
        drop(player);
        if let Some((flash, beep)) = flash_ms.zip(beep_ms) {
            if (beep - flash).abs() < MOST_APART_MS {
                println!("together {}", beep - flash);
                (flash_ms, beep_ms) = (None, None);
            } else if flash < beep {
                flash_ms = None;
            } else {
                beep_ms = None;
            }
        }
    }
    Ok(())
}
