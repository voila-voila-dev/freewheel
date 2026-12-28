//! What the studio's tests share.
#![allow(dead_code)] // each test file uses its part

use studio::programme::{Moment, Settings, Studio};
use studio::scene::{SceneCollection, SceneId};

pub const SECOND: u64 = 1_000_000;
pub const MINUTE: u64 = 60 * SECOND;
/// The scene file TypeScript's tests read too.
pub const EVERY_FIELD: &str =
    include_str!("../../../../packages/domain/fixtures/scenes-every-field.json");

pub fn scenes() -> SceneCollection {
    SceneCollection::parse(EVERY_FIELD).unwrap()
}

pub fn id(text: &str) -> SceneId {
    SceneId::new(text).unwrap()
}

pub fn studio() -> Studio {
    Studio::new(scenes(), Settings::default())
}

/// Every picture due up to `now_us`.
pub fn moments(studio: &mut Studio, now_us: u64) -> Vec<Moment> {
    core::iter::from_fn(|| studio.next_moment(now_us)).collect()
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
}
