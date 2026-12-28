//! Once a scene is on air, a picture and its sound allocate nothing.

#![allow(clippy::unwrap_used)]

mod support;

use alloc_counter::{CountingAllocator, count_allocations};
use support::{Run, SOLID, id, layer, show, test_card};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_picture_and_its_sound_allocate_nothing() {
    let camera = r#""kind":"camera","camera":"main""#;
    let layers = [
        layer(camera, [0, 0, 1920, 1080], SOLID),
        layer(camera, [100, 100, 480, 270], r#""opacity":0.5,"volume":1"#),
        layer(
            r##""kind":"value","value":"count","before":"","after":"","decimals":2,"size":80,"color":"#ffffff","shadow":false"##,
            [0, 0, 900, 90],
            SOLID,
        ),
        layer(
            r#""kind":"picture","file":"disc.png""#,
            [900, 500, 300, 300],
            SOLID,
        ),
    ];
    let mut run = Run::new(show(&layers, &layers, [320, 180]), test_card(640, 360));
    let mut mixed = vec![[0.0; 2]; 1600];
    for change in [None, Some("other")] {
        if let Some(scene) = change {
            run.studio.choose(&id("out"), &id(scene)).unwrap();
        }
        let moments: Vec<_> = (0..60).map(|_| run.next()).collect();
        // The first pictures of a scene, and of a fade, may prepare what they need.
        let (ready, steady) = moments.split_at(2);
        for moment in ready {
            run.compose(moment);
            run.mix(moment, &mut mixed);
        }
        let ((), allocations) = count_allocations(|| {
            for moment in steady {
                run.compose(moment);
                run.mix(moment, &mut mixed);
            }
        });
        assert_eq!(allocations, 0, "after {change:?}");
    }
}
