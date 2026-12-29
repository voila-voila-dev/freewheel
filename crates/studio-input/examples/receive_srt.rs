//! Listens for SRT and writes what comes, to judge it against ffmpeg (`labs/camera/run.sh`).
//!
//! `receive_srt <address> <file> [passphrase]`, until killed. Says on its output who comes and goes,
//! and every second how many bytes came and how many times some were lost.

use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::net::UdpSocket;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use studio_input::srt::{
    Passphrase, Secret, SrtEvent, SrtListener, SrtSettings, USUAL_LATENCY, serve,
};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [address, file, passphrase @ ..] = arguments.as_slice() else {
        return Err("receive_srt <address> <file> [passphrase]".into());
    };
    let passphrase = match passphrase.first() {
        Some(text) => Some(Passphrase::new(text).ok_or("a passphrase has 10 to 79 bytes")?),
        None => None,
    };
    let socket = UdpSocket::bind(address)?;
    let mut file = File::create(file)?;
    let settings = SrtSettings {
        passphrase,
        latency: USUAL_LATENCY,
    };
    let mut listener = SrtListener::new(Instant::now(), &settings, Secret::random()?);
    let (mut bytes_received, mut losses) = (0, 0);
    let mut said_at = Instant::now();
    serve(
        &socket,
        &mut listener,
        &AtomicBool::new(false),
        &mut |event| {
            match event {
                SrtEvent::Arrived => println!("arrived"),
                SrtEvent::Left => println!("left, {bytes_received} bytes, {losses} losses"),
                SrtEvent::Lost => losses += 1,
                SrtEvent::Bytes(bytes) => {
                    bytes_received += bytes.len();
                    if let Err(error) = file.write_all(bytes) {
                        eprintln!("{error}");
                    }
                }
            }
            if said_at.elapsed() > Duration::from_secs(1) {
                said_at = Instant::now();
                println!("{bytes_received} bytes, {losses} losses");
            }
        },
    )?;
    Ok(())
}
