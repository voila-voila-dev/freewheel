//! Damage is the same for the same seed, and leaves most units alone.

use codec_bench::Damage;

#[test]
fn a_seed_always_damages_the_same_way() {
    let unit: Vec<u8> = (0..=255).collect();
    let run = |seed| {
        let mut damage = Damage::new(seed);
        (0..100).map(|_| damage.apply(&unit)).collect::<Vec<_>>()
    };
    assert_eq!(run(7), run(7));
    assert_ne!(run(7), run(8));
    let untouched = run(7).iter().filter(|damaged| **damaged == unit).count();
    assert!((50..95).contains(&untouched), "{untouched}");
}

#[test]
fn an_empty_unit_is_fine() {
    let mut damage = Damage::new(1);
    for _ in 0..1000 {
        assert!(damage.apply(&[]).is_empty());
    }
}
