//! Whatever happens, in whatever order, on each show: during a live, exactly one picture for each output
//! at each instant, never a camera that is not there, *Private* always private, cues that always end,
//! and nothing on an output that comes from what was done to another.

#![allow(clippy::unwrap_used)]

mod support;

use studio::Id;
use studio::programme::{Moment, OnAir, OutputMoment, SavedState, Settings, Studio};
use studio::show::{Output, OutputScenes, Show, Value, ValueKind};
use support::{EVERY_FIELD, MATCH, MINUTE, PODCAST, Random, SECOND, id, show, text};

const RUNS: u64 = if cfg!(debug_assertions) { 10 } else { 300 };
const STEPS: u64 = 400;

fn private_scene<'a>(show: &'a Show, output: &'a Output) -> &'a Id {
    match &output.scenes {
        OutputScenes::Own { private, .. } => private,
        OutputScenes::SameAs(other) => {
            let mut outputs = show.outputs().iter();
            private_scene(show, outputs.find(|one| one.id == *other).unwrap())
        }
    }
}

/// The output whose scenes this one shows: itself, most often.
fn leader(output: &Output) -> &Id {
    match &output.scenes {
        OutputScenes::Own { .. } => &output.id,
        OutputScenes::SameAs(other) => other,
    }
}

struct Run {
    studio: Studio,
    /// The same, never told what is done to the first output alone.
    witness: Studio,
    now_us: u64,
    /// When the live on air began and the moments made since, as counted here.
    live: Option<(u64, u64)>,
    lives: u64,
    cues_seen: u64,
}

impl Run {
    fn both(&mut self, act: impl Fn(&mut Studio)) {
        let was = self.studio.on_air();
        act(&mut self.studio);
        act(&mut self.witness);
        self.follow_start(was);
    }

    fn follow_start(&mut self, was: OnAir) {
        if was != OnAir::Live && self.studio.on_air() == OnAir::Live {
            self.live = Some((self.now_us, 0));
            self.lives += 1;
        }
    }

    fn advance(&mut self, by_us: u64) {
        self.now_us += by_us;
        while let Some(moment) = self.studio.next_moment(self.now_us).cloned() {
            let witness = self.witness.next_moment(self.now_us).unwrap();
            assert_eq!(moment.number, witness.number);
            let first = &self.studio.show().outputs()[0].id;
            for (index, output) in self.studio.show().outputs().iter().enumerate() {
                if leader(output) != first {
                    assert_eq!(moment.outputs[index], witness.outputs[index]);
                }
            }
            self.check(&moment);
        }
        assert!(self.witness.next_moment(self.now_us).is_none());
        assert_eq!(self.studio.on_air(), self.witness.on_air());
        if self.studio.on_air() == OnAir::Live {
            let (start, made) = self.live.unwrap();
            let rate = self.studio.show().picture_rate().per_second();
            let due = (self.now_us - start) * rate / SECOND + 1;
            // Each due time is rounded down to a microsecond: one picture may be there already.
            assert!(made == due || made == due + 1, "{made} moments, {due} due");
        }
    }

    fn check(&mut self, moment: &Moment) {
        let (_, made) = self.live.as_mut().unwrap();
        assert_eq!(moment.number, *made);
        *made += 1;
        let show = self.studio.show();
        assert_eq!(moment.outputs.len(), show.outputs().len());
        assert_eq!(moment.cameras.len(), show.cameras().len());
        for (output, got) in show.outputs().iter().zip(&moment.outputs) {
            self.cues_seen += u64::from(got.sound.is_some());
            self.check_output(output, got, moment);
        }
    }

    fn check_output(&self, output: &Output, got: &OutputMoment, moment: &Moment) {
        let show = self.studio.show();
        assert!(show.scene(&got.shown.scene).is_some());
        assert!(got.shown.since <= moment.number);
        for camera in show.cameras_shown(&got.shown.scene) {
            assert!(moment.cameras[*camera].is_some());
        }
        if self.studio.is_private(&output.id) || self.studio.is_private(leader(output)) {
            assert_eq!(&got.shown.scene, private_scene(show, output));
            assert!(got.fade.is_none() && got.sound.is_none());
        } else if self.studio.is_locked(leader(output)) {
            assert!(got.sound.is_none());
        }
        if let Some(fade) = &got.fade {
            assert!((1..fade.steps).contains(&fade.step) && fade.from != got.shown);
        }
        if let Some(sound) = &got.sound {
            let longest = show.cues().iter().map(|cue| cue.lasts_us).max().unwrap();
            let pictures = show.picture_rate().pictures_in(longest) + 1;
            assert!(moment.number - sound.since <= pictures, "a cue that lasts");
        }
    }

    fn crash(&mut self, down_us: u64, clock_us: u64) {
        for studio in [&mut self.studio, &mut self.witness] {
            let saved = SavedState::parse(&studio.saved_state(self.now_us).to_text()).unwrap();
            let show = studio.show().clone();
            *studio = Studio::resume(show, Settings::default(), &saved, down_us, clock_us);
        }
        self.now_us = clock_us;
        self.live = None;
        self.follow_start(OnAir::Ready);
    }

    /// Something a person does to one output, any but the first unless `first`.
    fn touch_one(&mut self, random: &mut Random, first: bool) {
        let show = self.studio.show();
        let outputs = show.outputs();
        let output = if first {
            outputs[0].id.clone()
        } else {
            random.pick(&outputs[1..]).id.clone()
        };
        let scene = random.pick(show.scenes()).id.clone();
        let (what, yes) = (random.below(4), random.below(2) == 0);
        let act = |studio: &mut Studio| match what {
            // Outputs that show another refuse the first two.
            0 => drop(studio.choose(&output, &scene)),
            1 => drop(studio.lock(&output, yes)),
            2 => studio.hide(Some(&output), yes).unwrap(),
            _ => studio.mute(Some(&output), yes).unwrap(),
        };
        if first {
            act(&mut self.studio);
        } else {
            self.both(act);
        }
    }

    fn event(&mut self, random: &mut Random) {
        let show = self.studio.show();
        let event = random.pick(show.events());
        let said: Vec<(Id, Value)> = event
            .details
            .iter()
            .map(|detail| {
                let list = show
                    .lists()
                    .iter()
                    .find(|one| Some(&one.id) == detail.list.as_ref());
                let said = list.map_or("New", |list| random.pick(&list.entries).id.as_str());
                (detail.value.clone(), text(said))
            })
            .collect();
        let (event, now_us) = (event.id.clone(), self.now_us);
        self.both(|studio| studio.event(&event, &said, now_us).unwrap());
    }

    fn set_value(&mut self, random: &mut Random) {
        let slot = random.pick(self.studio.show().values()).clone();
        let value = match slot.start.kind() {
            ValueKind::Number => Value::Number(f64::from(u8::try_from(random.below(100)).unwrap())),
            ValueKind::Text => text("Something"),
            ValueKind::File => Value::File(None),
        };
        self.both(|studio| studio.set_value(&slot.id, value.clone()).unwrap());
    }

    fn step(&mut self, random: &mut Random, inputs: &[Id]) {
        let now_us = self.now_us;
        match random.below(60) {
            0 | 1 => self.both(|studio| studio.start(now_us)),
            2 if random.below(4) == 0 => self.both(Studio::stop),
            3..=6 => self.touch_one(random, true),
            7..=9 => self.touch_one(random, false),
            10 => {
                let hidden = random.below(2) == 0;
                self.both(|studio| studio.hide(None, hidden).unwrap());
            }
            11 => {
                let (down_us, clock_us) = (random.below(20 * MINUTE), random.below(MINUTE));
                self.crash(down_us, clock_us);
            }
            12 => self.both(|studio| {
                let same = studio.show().clone();
                studio.replace_show(same, now_us).unwrap();
            }),
            // Long enough, sometimes, for a live to end by itself: a few runs of it are enough.
            13 if random.below(6) == 0 => self.advance(random.below(20 * MINUTE)),
            14..=19 => self.advance(random.below(3 * SECOND)),
            20..=25 => self.event(random),
            26 | 27 => self.set_value(random),
            _ => {
                let input = random.pick(inputs).clone();
                self.both(|studio| studio.picture(&input, now_us).unwrap());
            }
        }
        self.advance(random.below(50_000));
    }
}

#[test]
fn one_picture_and_its_sound_for_every_instant_and_every_output() {
    for (name, file) in [
        ("every field", EVERY_FIELD),
        ("match", MATCH),
        ("podcast", PODCAST),
    ] {
        let show = show(file);
        let inputs: Vec<Id> = show
            .cameras()
            .iter()
            .flat_map(|camera| camera.inputs.clone())
            .collect();
        let (mut lives, mut cues) = (0, 0);
        for seed in 0..RUNS {
            let mut random = Random(seed);
            let studio = Studio::new(show.clone(), Settings::default());
            let mut run = Run {
                witness: studio.clone(),
                studio,
                now_us: random.below(MINUTE),
                live: None,
                lives: 0,
                cues_seen: 0,
            };
            for _ in 0..STEPS {
                run.step(&mut random, &inputs);
            }
            lives += run.lives;
            cues += run.cues_seen;
        }
        assert!(lives > RUNS, "{name}: {lives} lives in {RUNS} runs");
        assert!(cues > RUNS, "{name}: {cues} pictures of a cue");
    }
}

/// Left alone, an output always goes back to the scene people chose.
#[test]
fn every_cue_gives_back_what_was_on_air() {
    for seed in 0..RUNS {
        let mut random = Random(seed);
        let mut studio = Studio::new(show(MATCH), Settings::default());
        studio.start(0);
        let mut now_us = 0;
        for _ in 0..random.below(60) {
            let event = *random.pick(&["goal-against", "corner", "goal"]);
            let said = if event == "goal" {
                vec![(id("player"), text("10"))]
            } else {
                Vec::new()
            };
            studio.event(&id(event), &said, now_us).unwrap();
            now_us += random.below(5 * SECOND);
            while studio.next_moment(now_us).is_some() {}
        }
        // The longest patience, 20 s, then the longest cue, 8 s, then a fade.
        let mut last = None;
        while let Some(moment) = studio.next_moment(now_us + 30 * SECOND) {
            last = Some(moment.clone());
        }
        let giant_screen = &last.unwrap().outputs[1];
        assert_eq!(giant_screen.shown.scene, id("board"));
        assert!(giant_screen.fade.is_none() && giant_screen.sound.is_none());
    }
}
