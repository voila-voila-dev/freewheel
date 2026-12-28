//! What the studio's tests share.
#![allow(dead_code)] // each test file uses its part

use studio::Id;
use studio::programme::{Moment, OutputMoment, Settings, Studio};
use studio::show::{Show, Value};

pub const SECOND: u64 = 1_000_000;
pub const MINUTE: u64 = 60 * SECOND;
/// The show files TypeScript's tests read too.
pub const EVERY_FIELD: &str =
    include_str!("../../../../packages/domain/fixtures/show-every-field.json");
pub const BIKE: &str = include_str!("../../../../packages/domain/fixtures/show-bike.json");
pub const MATCH: &str = include_str!("../../../../packages/domain/fixtures/show-match.json");
pub const PODCAST: &str = include_str!("../../../../packages/domain/fixtures/show-podcast.json");

pub fn show(text: &str) -> Show {
    Show::parse(text).unwrap()
}

pub fn id(text: &str) -> Id {
    Id::new(text).unwrap()
}

pub fn text(text: &str) -> Value {
    Value::text(text).unwrap()
}

pub fn studio_of(text: &str) -> Studio {
    Studio::new(show(text), Settings::default())
}

pub fn studio() -> Studio {
    studio_of(EVERY_FIELD)
}

/// Every moment due up to `now_us`.
pub fn moments(studio: &mut Studio, now_us: u64) -> Vec<Moment> {
    core::iter::from_fn(|| studio.next_moment(now_us).cloned()).collect()
}

/// Plays from `from_us` to `to_us`, pictures coming through `inputs` at the show's rate.
pub fn play(studio: &mut Studio, inputs: &[&str], from_us: u64, to_us: u64) -> Vec<Moment> {
    let period = SECOND / studio.show().picture_rate().per_second();
    let mut made = Vec::new();
    let mut now_us = from_us;
    while now_us < to_us {
        for input in inputs {
            studio.picture(&id(input), now_us).unwrap();
        }
        made.extend(moments(studio, now_us));
        now_us += period;
    }
    made
}

/// What the output at `index` got.
pub fn on(made: &[Moment], index: usize) -> Vec<OutputMoment> {
    made.iter()
        .map(|moment| moment.outputs[index].clone())
        .collect()
}

/// The scenes the output at `index` showed, one after another.
pub fn scenes_on(made: &[Moment], index: usize) -> Vec<String> {
    let mut scenes: Vec<String> = on(made, index)
        .into_iter()
        .map(|output| output.shown.scene.to_string())
        .collect();
    scenes.dedup();
    scenes
}

/// A small deterministic generator (`SplitMix64`).
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let index = self.below(items.len() as u64);
        &items[usize::try_from(index).unwrap()]
    }
}
