//! What is kept is found again; what is damaged is said.

#![allow(clippy::unwrap_used)]

mod support;

use std::fs;
use std::path::Path;
use std::sync::mpsc::channel;
use std::thread::sleep;
use std::time::Duration;

use freewheel_studio::state_file::StateFile;
use studio::programme::{SavedState, Settings, Studio};
use support::{folder, show};

fn state(live_us: u64) -> SavedState {
    let mut studio = Studio::new(show(), Settings::default());
    studio.start(0);
    studio.saved_state(live_us)
}

fn wait_for(file: &Path, state: &SavedState) {
    for _ in 0..500 {
        if let Ok(Some(earlier)) = StateFile::read(file)
            && earlier.state == *state
        {
            assert!(earlier.down_us < 60_000_000);
            return;
        }
        sleep(Duration::from_millis(10));
    }
    unreachable!("{} never held that state", file.display());
}

#[test]
fn the_last_state_is_found_again() {
    let file = folder("kept").join("state.json");
    assert!(StateFile::read(&file).unwrap().is_none());
    let kept = StateFile::start(file.clone(), |_| ()).unwrap();
    for live_us in [1_000_000, 2_000_000] {
        assert!(kept.keep(state(live_us)));
        wait_for(&file, &state(live_us));
    }
}

#[test]
fn a_damaged_file_is_said() {
    let file = folder("damaged").join("state.json");
    fs::write(&file, "{\"version\":1").unwrap();
    assert!(StateFile::read(&file).is_err());
}

#[test]
fn a_disk_that_refuses_is_told_once_and_stops_nothing() {
    let folder = folder("refused");
    let file = folder.join("missing").join("state.json");
    let (problems, told) = channel();
    let kept = StateFile::start(file.clone(), move |_| problems.send(()).unwrap()).unwrap();
    for _ in 0..5 {
        while !kept.keep(state(1_000_000)) {
            sleep(Duration::from_millis(1));
        }
    }
    told.recv_timeout(Duration::from_secs(5)).unwrap();
    fs::create_dir(folder.join("missing")).unwrap();
    while !kept.keep(state(3_000_000)) {
        sleep(Duration::from_millis(1));
    }
    wait_for(&file, &state(3_000_000));
    assert!(told.try_recv().is_err(), "told more than once");
}
