//! Whatever happens, in whatever order: during a live, exactly one picture for each thirtieth of a
//! second, never a camera that is not there, and *Private* always private.

#![allow(clippy::unwrap_used)]

mod support;

use studio::programme::{
    InputId, Moment, OnAir, PICTURES_PER_SECOND, SavedState, Settings, Studio,
};
use support::{MINUTE, Random, SECOND, id, scenes, studio};

const RUNS: u64 = if cfg!(debug_assertions) { 60 } else { 5_000 };
const EVENTS: u64 = 400;
const SCENES: [&str; 5] = [
    "camera",
    "camera-info",
    "picture-in-picture",
    "back-soon",
    "private",
];

struct Run {
    studio: Studio,
    now_us: u64,
    /// When the live on air began and the pictures made since, as counted here.
    live: Option<(u64, u64)>,
    lives: u64,
}

impl Run {
    fn follow_start(&mut self, was: OnAir) {
        if was != OnAir::Live && self.studio.on_air() == OnAir::Live {
            self.live = Some((self.now_us, 0));
            self.lives += 1;
        }
    }

    fn advance(&mut self, by_us: u64) {
        self.now_us += by_us;
        while let Some(moment) = self.studio.next_moment(self.now_us) {
            self.check(&moment);
        }
        if self.studio.on_air() == OnAir::Live {
            let (start, made) = self.live.unwrap();
            let due = (self.now_us - start) * PICTURES_PER_SECOND / SECOND + 1;
            // Each due time is rounded down to a microsecond: one picture may be there already.
            assert!(made == due || made == due + 1, "{made} pictures, {due} due");
        }
    }

    fn check(&mut self, moment: &Moment) {
        let (_, made) = self.live.as_mut().unwrap();
        assert_eq!(moment.number, *made);
        *made += 1;
        let scenes = self.studio.scenes();
        assert!(scenes.get(&moment.scene).is_some());
        assert!(moment.camera.is_some() || !scenes.shows_camera(&moment.scene));
        if self.studio.chosen() == scenes.private() {
            assert_eq!((&moment.scene, &moment.fade), (scenes.private(), &None));
        }
        if let Some(fade) = &moment.fade {
            assert!((1..fade.steps).contains(&fade.step) && fade.from != moment.scene);
        }
    }

    fn crash(&mut self, down_us: u64, clock_us: u64) {
        let text = self.studio.saved_state(self.now_us).to_text();
        let saved = SavedState::parse(&text).unwrap();
        self.now_us = clock_us;
        self.studio = Studio::resume(scenes(), Settings::default(), &saved, down_us, self.now_us);
        self.live = None;
        self.follow_start(OnAir::Ready);
    }
}

#[test]
fn one_picture_and_its_sound_for_every_instant() {
    let mut lives = 0;
    for seed in 0..RUNS {
        let mut random = Random(seed);
        let mut run = Run {
            studio: studio(),
            now_us: random.below(MINUTE),
            live: None,
            lives: 0,
        };
        for _ in 0..EVENTS {
            let was = run.studio.on_air();
            match random.below(40) {
                0 => run.studio.start(run.now_us),
                1 if random.below(4) == 0 => run.studio.stop(),
                2..=4 => {
                    let scene = SCENES[usize::try_from(random.below(5)).unwrap()];
                    run.studio.choose(&id(scene)).unwrap();
                }
                5 => run.studio.mute(random.below(2) == 0),
                6 => {
                    let (down, clock) = (random.below(20 * MINUTE), random.below(MINUTE));
                    run.crash(down, clock);
                }
                7 => run.studio.replace_scenes(scenes()),
                8 => run.advance(random.below(16 * MINUTE)),
                9..=12 => run.advance(random.below(3 * SECOND)),
                number => {
                    let input = InputId::ALL[usize::try_from(number % 2).unwrap()];
                    run.studio.picture(input, run.now_us);
                }
            }
            run.follow_start(was);
            run.advance(random.below(50_000));
        }
        lives += run.lives;
    }
    assert!(lives > RUNS, "{lives} lives in {RUNS} runs");
}
