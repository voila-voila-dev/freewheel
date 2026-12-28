//! What the composition shows.

use codec_bench::{Composition, Overlay, Picture};

fn grey(width: usize, height: usize, value: u8) -> Picture {
    let mut picture = Picture::black(width, height);
    picture.bytes_mut().fill(value);
    picture
}

#[test]
fn an_overlay_covers_by_its_opacity_and_only_its_place() {
    let overlay = Overlay::new(grey(4, 4, 200), 2, 2, |x, _| if x < 2 { 255 } else { 0 });
    let mut composition = Composition::new(8, 8);
    let shown = composition.compose(&grey(8, 8, 100), &[overlay]);
    for (index, value) in shown.planes()[0].iter().enumerate() {
        let (x, y) = (index % 8, index / 8);
        let covered = (2..4).contains(&x) && (2..6).contains(&y);
        assert_eq!(*value, if covered { 200 } else { 100 }, "at {x}, {y}");
    }
}

#[test]
fn half_opacity_is_half_way() {
    let overlay = Overlay::new(grey(2, 2, 200), 0, 0, |_, _| 128);
    let mut composition = Composition::new(2, 2);
    let shown = composition.compose(&grey(2, 2, 100), &[overlay]);
    assert!(shown.bytes().iter().all(|value| *value == 150));
}

#[test]
fn an_overlay_may_stick_out() {
    let overlay = Overlay::new(grey(8, 8, 200), 4, 4, |_, _| 255);
    let mut composition = Composition::new(6, 6);
    let shown = composition.compose(&grey(6, 6, 100), &[overlay]);
    assert_eq!(shown.planes()[0][35], 200);
    assert_eq!(shown.planes()[0][0], 100);
}

#[test]
fn a_camera_of_another_size_fills_the_canvas() {
    let mut composition = Composition::new(16, 8);
    let shown = composition.compose(&grey(6, 4, 77), &[]);
    assert!(shown.bytes().iter().all(|value| *value == 77));
}
