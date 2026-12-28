//! `measure-composition`: the CPU a 1080p scene of four layers takes: the camera, a picture, a line
//! of text, live data. Once with a 1080p camera, once with a 720p one to scale up.

use std::hint::black_box;
use std::time::Instant;

use codec_bench::{Composition, Overlay, Picture, Timings};

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const PICTURES: u32 = 300;
const PICTURES_PER_SECOND: f64 = 30.0;

fn main() {
    // Opacities as a logo with soft edges, or letters, would have: they vary from pixel to pixel.
    let soft = |x: usize, y: usize| (x * 7 + y * 13).to_le_bytes()[0];
    let overlays = [
        Overlay::new(Picture::black(480, 270), 1400, 40, soft),
        Overlay::new(Picture::black(1920, 120), 0, 940, soft),
        Overlay::new(Picture::black(600, 200), 40, 40, soft),
    ];
    for (camera_width, camera_height) in [(WIDTH, HEIGHT), (1280, 720)] {
        let mut camera = Picture::black(camera_width, camera_height);
        for (index, byte) in camera.bytes_mut().iter_mut().enumerate() {
            *byte = index.to_le_bytes()[0];
        }
        let mut composition = Composition::new(WIDTH, HEIGHT);
        let mut timings = Timings::default();
        for _ in 0..PICTURES {
            let started = Instant::now();
            black_box(composition.compose(black_box(&camera), black_box(&overlays)));
            timings.push(started.elapsed());
        }
        println!(
            "camera={camera_width}x{camera_height} cpu_ms_per_s={:.0} p50_ms={:.2} p99_ms={:.2}",
            timings.total().as_secs_f64() * 1000.0 * PICTURES_PER_SECOND / f64::from(PICTURES),
            timings.percentile_ms(50),
            timings.percentile_ms(99),
        );
    }
}
