//! `freewheel-studio <config.json>`: receives the cameras, makes the live, feeds the platforms, until
//! killed. Started again, it goes on with the live it was making.

use std::error::Error;
use std::net::UdpSocket;
use std::path::Path;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use freewheel_studio::config::{Config, InputConfig};
use freewheel_studio::engine::{Earlier, Engine, Prepared, WayIn};
use freewheel_studio::on_air::OnAir;
use freewheel_studio::report::{Report, say};
use freewheel_studio::state_file::StateFile;
use studio::programme::{OnAir as LiveState, Settings};
use studio_composition::{Media, MediaError};
use studio_input::camera::CameraInput;
use studio_input::srt::Secret;
use studio_input::video::Videos;
use studio_platforms::Trust;

/// How often the state is kept: a crash forgets no more.
const KEEP_EVERY: Duration = Duration::from_secs(1);

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let (Some(config), None) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: freewheel-studio <config.json>");
        return ExitCode::from(2);
    };
    match run(Path::new(&config)) {
        Ok(never) => match never {},
        Err(error) => {
            say(&format!("studio stopped: {error}"));
            ExitCode::FAILURE
        }
    }
}

fn run(config: &Path) -> Result<core::convert::Infallible, Box<dyn Error>> {
    let config = Config::read(config)?;
    let media = Media::read(&config.media, &config.show).map_err(|errors| all(&errors))?;
    let videos = Videos::read(&config.media, &config.show).map_err(|errors| all(&errors))?;
    let earlier = read_state(&config.state);
    let state_file = StateFile::start(config.state, |error| {
        say(&format!("state not kept: {error}"));
    })?;
    let mut on_air = OnAir::new(
        Trust::public()?,
        config
            .outputs
            .iter()
            .map(|output| (output.index, output.platforms.clone()))
            .collect(),
    );

    let began = Instant::now();
    // They listen until they are dropped.
    let cameras = config
        .inputs
        .iter()
        .map(|input| listen(input, began))
        .collect::<Result<Vec<_>, _>>()?;
    let ways_in = config.inputs.into_iter().zip(&cameras);
    let mut engine = Engine::new(
        Prepared {
            show: config.show,
            media,
            videos,
            ways_in: ways_in
                .map(|(input, camera)| WayIn {
                    id: input.id,
                    player: camera.shared_player(),
                })
                .collect(),
            outputs: config
                .outputs
                .iter()
                .map(|output| (output.index, output.encoding))
                .collect(),
        },
        Settings::default(),
        earlier.as_ref(),
    )?;

    let mut report = Report::default();
    let mut kept: Option<(LiveState, Instant)> = None;
    let mut due = Duration::ZERO;
    loop {
        thread::sleep(due.saturating_sub(began.elapsed()));
        let now = began.elapsed();
        if engine.studio().on_air() == LiveState::Live {
            report.late(now.saturating_sub(due));
        }
        let now_us = u64::try_from(now.as_micros())?;
        due = Duration::from_micros(engine.advance(now_us, &mut on_air)?);
        let studio = engine.studio();
        report.follow(studio, on_air.statuses());
        let state = studio.on_air();
        if kept.is_none_or(|(known, at)| known != state || at.elapsed() >= KEEP_EVERY)
            && state_file.keep(studio.saved_state(now_us))
        {
            kept = Some((state, Instant::now()));
        }
    }
}

fn listen(input: &InputConfig, began: Instant) -> Result<CameraInput, Box<dyn Error>> {
    let socket = UdpSocket::bind(input.listen)
        .map_err(|error| format!("{} cannot listen on {}: {error}", input.id, input.listen))?;
    say(&format!("input {} listens on {}", input.id, input.listen));
    Ok(CameraInput::start(
        socket,
        &input.srt,
        Secret::random()?,
        began,
    )?)
}

/// A state that cannot be read must not keep the studio from working.
fn read_state(path: &Path) -> Option<Earlier> {
    StateFile::read(path).unwrap_or_else(|error| {
        say(&format!("state forgotten: {}: {error}", path.display()));
        None
    })
}

fn all(errors: &[MediaError]) -> String {
    let said: Vec<String> = errors.iter().map(ToString::to_string).collect();
    said.join("; ")
}
