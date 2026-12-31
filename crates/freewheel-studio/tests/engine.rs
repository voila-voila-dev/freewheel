//! The live never stops, whatever the camera does. On a simulated clock.

#![allow(clippy::unwrap_used)]

mod support;

use std::io;
use std::sync::{Arc, Mutex};

use freewheel_studio::engine::{Earlier, Engine, EngineOutput, Prepared, WayIn};
use studio::Id;
use studio::programme::{Command, OnAir, Settings};
use studio_composition::{Media, Picture};
use studio_encoding::{Encoded, EncodedKind, EncodingSettings};
use studio_input::decoding::{H264Decoder, PictureDecoder};
use studio_input::mpeg_ts::Timestamp;
use studio_input::playback::Player;
use studio_input::video::Videos;
use support::{folder, show};

const RATE: u64 = 30;
const TICKS_PER_PICTURE: u64 = 3000;
const WHITE: u8 = 235;
/// The encoder looks ahead: its last pictures are still in it.
const IN_THE_ENCODER: usize = 60;

/// Keeps what comes out, and decodes it.
#[derive(Default)]
struct Viewer {
    began: u32,
    ended: u32,
    /// Pictures seen before their encoding.
    made: usize,
    pictures: usize,
    sounds: usize,
    last_us: u64,
    decoder: Option<H264Decoder>,
    /// How bright the middle of each picture is.
    brightness: Vec<u8>,
}

impl EngineOutput for Viewer {
    fn began(&mut self, _: usize, _: &EncodingSettings) -> io::Result<()> {
        self.began += 1;
        self.last_us = 0;
        self.decoder = Some(H264Decoder::new());
        Ok(())
    }

    fn made(&mut self, _: usize, picture: &Picture) {
        assert_eq!((picture.width(), picture.height()), (160, 90));
        self.made += 1;
    }

    fn encoded(&mut self, _: usize, encoded: &Encoded<'_>) {
        assert!(encoded.decoded_at_us >= self.last_us, "time went back");
        self.last_us = encoded.decoded_at_us;
        if encoded.kind == EncodedKind::Sound {
            self.sounds += 1;
            return;
        }
        self.pictures += 1;
        let brightness = &mut self.brightness;
        let mut watch = |_, picture: &mut Picture| {
            let [luma, ..] = picture.planes();
            brightness.push(luma[luma.len() / 2]);
        };
        let decoder = self.decoder.as_mut().unwrap();
        decoder.decode(encoded.bytes, 0, &mut watch).unwrap();
    }

    fn ended(&mut self) {
        self.ended += 1;
    }
}

struct Run {
    engine: Engine,
    players: [Arc<Mutex<Player>>; 2],
    viewer: Viewer,
    /// Pictures' time since the beginning.
    now: u64,
    scenes: Vec<String>,
}

impl Run {
    fn new(name: &str, earlier: Option<&Earlier>) -> Self {
        let show = show();
        let players: [Arc<Mutex<Player>>; 2] = Default::default();
        let ways_in = ["first", "second"].iter().zip(&players);
        let encoding = EncodingSettings {
            width: 160,
            height: 90,
            pictures_per_second: 30,
            picture_bps: 500_000,
            sound_bps: EncodingSettings::SOUND_BPS,
        };
        let prepared = Prepared {
            media: Media::read(&folder(name), &show).unwrap(),
            videos: Videos::default(),
            ways_in: ways_in
                .map(|(id, player)| WayIn {
                    id: Id::new(id).unwrap(),
                    player: Arc::clone(player),
                })
                .collect(),
            outputs: vec![(0, encoding)],
            show,
        };
        Self {
            engine: Engine::new(prepared, Settings::default(), earlier).unwrap(),
            players,
            viewer: Viewer::default(),
            now: 0,
            scenes: Vec::new(),
        }
    }

    fn ask(&mut self, command: Command) {
        let now_us = self.now * 1_000_000 / RATE;
        self.engine.obey(command, now_us, &mut self.viewer).unwrap();
    }

    /// `seconds` go by, with a white picture 30 times a second through each of these ways in.
    fn go_on(&mut self, seconds: u64, through: &[usize]) {
        for _ in 0..seconds * RATE {
            let now_us = self.now * 1_000_000 / RATE;
            for way in through {
                let mut picture = Picture::black(160, 90);
                picture.planes_mut()[0].fill(WHITE);
                let stamp = Timestamp::from_ticks(self.now * TICKS_PER_PICTURE);
                let mut player = self.players[*way].lock().unwrap();
                player.put_picture(now_us, stamp, &mut picture);
            }
            self.engine.advance(now_us, &mut self.viewer).unwrap();
            let studio = self.engine.studio();
            if studio.on_air() == OnAir::Live {
                let scene = studio.moment().outputs[0].shown.scene.to_string();
                if self.scenes.last() != Some(&scene) {
                    self.scenes.push(scene);
                }
            }
            self.now += 1;
        }
    }
}

#[test]
fn the_live_goes_on_while_the_camera_is_away() {
    let mut run = Run::new("away", None);
    run.go_on(2, &[]);
    assert_eq!(run.viewer.began, 0, "no live without a camera");
    run.go_on(5, &[0]);
    run.go_on(6, &[]);
    run.go_on(5, &[0]);
    assert_eq!(run.scenes, ["camera", "waiting", "camera"]);
    assert_eq!((run.viewer.began, run.viewer.ended), (1, 0));
    let made = usize::try_from(16 * RATE).unwrap();
    // A little less: the first picture waits for its time, 200 ms ahead.
    let given = run.viewer.pictures + IN_THE_ENCODER;
    assert!(given >= made - 10, "{given} pictures out of {made}");
    // 46.875 pieces of sound a second, for the same time.
    let sounds_for = run.viewer.pictures * 48_000 / 1024 / 30;
    assert!(run.viewer.sounds.abs_diff(sounds_for) < 10);
}

/// The camera and the waiting scene are both white: a picture that is not is a hole between them.
#[test]
fn nothing_shows_between_the_camera_and_the_waiting_scene() {
    let mut run = Run::new("between", None);
    run.go_on(4, &[0]);
    run.go_on(4, &[]);
    run.go_on(4, &[0]);
    run.go_on(3, &[]);
    assert_eq!(run.scenes, ["camera", "waiting", "camera", "waiting"]);
    assert!(run.viewer.brightness.len() > 300);
    let darkest = run.viewer.brightness.iter().min().unwrap();
    assert!(*darkest > WHITE - 10, "a picture as dark as {darkest}");
}

#[test]
fn the_other_way_in_takes_over_without_the_waiting_scene() {
    let mut run = Run::new("other-way", None);
    run.go_on(4, &[0, 1]);
    let through = |run: &Run| run.engine.studio().moment().cameras[0].clone().unwrap();
    assert_eq!(through(&run).as_str(), "first");
    run.go_on(4, &[1]);
    assert_eq!(through(&run).as_str(), "second");
    assert_eq!(run.scenes, ["camera"]);
}

#[test]
fn a_live_ends_after_a_long_absence_and_another_can_begin() {
    let mut run = Run::new("long", None);
    run.go_on(3, &[0]);
    run.go_on(32, &[]);
    assert_eq!((run.viewer.began, run.viewer.ended), (1, 1));
    run.go_on(3, &[0]);
    assert_eq!((run.viewer.began, run.viewer.ended), (2, 1));
}

#[test]
fn after_a_crash_the_live_is_on_again_at_once() {
    let mut run = Run::new("before-crash", None);
    run.go_on(5, &[0]);
    let state = run.engine.studio().saved_state(5_000_000);
    let earlier = |down_us| Earlier {
        state: state.clone(),
        down_us,
    };

    let mut run = Run::new("after-crash", Some(&earlier(4_000_000)));
    run.go_on(1, &[]);
    assert_eq!(run.viewer.began, 1, "it does not wait for the camera");
    run.go_on(3, &[0]);
    assert_eq!(run.scenes, ["waiting", "camera"]);
    // The crash and what came after count.
    let lasted_us = run.engine.studio().live_us(4_000_000);
    assert_eq!(lasted_us, state.live_us + 8_000_000);

    let mut run = Run::new("much-later", Some(&earlier(40_000_000)));
    run.go_on(1, &[]);
    assert_eq!(run.viewer.began, 0, "that live is over");
}

/// Held up for 3 s, by the machine for instance: every picture is made all the same.
#[test]
fn an_engine_held_up_makes_what_it_missed() {
    let mut run = Run::new("held-up", None);
    run.go_on(3, &[0]);
    let before = run.engine.studio().moment().number;
    run.now += 3 * RATE;
    run.go_on(1, &[0]);
    assert_eq!(run.engine.studio().moment().number, before + 4 * RATE);
}

#[test]
fn what_is_asked_is_on_air_at_the_next_picture() {
    let mut run = Run::new("asked", None);
    run.go_on(3, &[0]);
    let made = run.viewer.made;
    run.ask(Command::Hide {
        output: None,
        private: true,
    });
    let now_us = run.now * 1_000_000 / RATE;
    run.engine.advance(now_us, &mut run.viewer).unwrap();
    assert_eq!(run.viewer.made, made + 1);
    let shown = &run.engine.studio().moment().outputs[0].shown;
    assert_eq!(shown.scene.as_str(), "private");
}

/// Late, it still has old pictures to make: none of them may show what somebody just hid.
#[test]
fn private_does_not_wait_until_an_engine_held_up_has_caught_up() {
    let mut run = Run::new("held-up-private", None);
    run.go_on(3, &[0]);
    let due_us = run.engine.studio().next_due_us().unwrap();
    let now_us = due_us + 3_000_000;
    run.engine.step(now_us, &mut run.viewer).unwrap();
    let hide = Command::Hide {
        output: None,
        private: true,
    };
    run.engine.obey(hide, due_us, &mut run.viewer).unwrap();
    let mut made = 0;
    while run.engine.step(now_us, &mut run.viewer).unwrap() <= now_us {
        let shown = &run.engine.studio().moment().outputs[0].shown;
        assert_eq!(shown.scene.as_str(), "private");
        made += 1;
    }
    assert!(made > 2 * RATE, "{made} pictures were missed");
}

#[test]
fn a_live_stopped_then_started_at_once_is_another_one() {
    let mut run = Run::new("again", None);
    run.go_on(3, &[0]);
    run.ask(Command::Stop);
    assert_eq!((run.viewer.began, run.viewer.ended), (1, 1));
    run.ask(Command::Start);
    run.go_on(3, &[0]);
    assert_eq!((run.viewer.began, run.viewer.ended), (2, 1));
    run.ask(Command::Stop);
    run.go_on(1, &[0]);
    assert_eq!((run.viewer.began, run.viewer.ended), (2, 2));
}
