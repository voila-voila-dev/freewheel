//! Which recording goes up now (M1b step 9).

use std::fs;
use std::time::Duration;

use bonding_protocol::freewheel::RecordingId;
use bonding_sender::server::{ASIDE_FOR, FileMark, ListedRecording, RecordingQueue};

const ID: RecordingId = RecordingId::from_bytes([3; RecordingId::LEN]);
const NOW: Duration = Duration::from_secs(1);

/// `count` marks of real files: marks only come from files.
fn marks(count: usize) -> Vec<FileMark> {
    let directory = std::env::temp_dir().join(format!(
        "freewheel-queue-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::create_dir_all(&directory);
    let marks = (0..count)
        .filter_map(|index| {
            let path = directory.join(index.to_string());
            fs::write(&path, []).ok()?;
            fs::metadata(&path)
                .ok()
                .map(|metadata| FileMark::of(&metadata))
        })
        .collect();
    let _ = fs::remove_dir_all(&directory);
    marks
}

fn listed(marks: &[FileMark], bytes: &[u64]) -> Vec<ListedRecording> {
    marks
        .iter()
        .zip(bytes)
        .enumerate()
        .map(|(index, (mark, bytes))| ListedRecording {
            mark: *mark,
            name: format!("ride-{index}.ts").into(),
            bytes: *bytes,
        })
        .collect()
}

fn current(queue: &RecordingQueue, now: Duration) -> Option<(FileMark, bool)> {
    queue
        .current(now)
        .map(|(recording, finished)| (recording.listed.mark, finished))
}

#[test]
fn the_oldest_not_safe_goes_first_and_the_newest_may_still_grow() {
    let marks = marks(3);
    let mut queue = RecordingQueue::default();
    assert_eq!(current(&queue, NOW), None);
    queue.update(listed(&marks, &[10, 20, 30]));
    assert_eq!(current(&queue, NOW), Some((marks[0], true)));
    queue.on_safe(marks[0], 5, false);
    assert_eq!(current(&queue, NOW), Some((marks[0], true)), "half of it");
    queue.on_safe(marks[0], 10, true);
    assert_eq!(current(&queue, NOW), Some((marks[1], true)));
    queue.on_safe(marks[1], 20, true);
    assert_eq!(current(&queue, NOW), Some((marks[2], false)));
    queue.on_safe(marks[2], 30, true);
    assert_eq!(current(&queue, NOW), None);
    queue.update(listed(&marks, &[10, 20, 31]));
    assert_eq!(current(&queue, NOW), Some((marks[2], false)), "it grew");
}

#[test]
fn an_unreadable_one_does_not_hold_the_others_and_is_tried_again() {
    let marks = marks(2);
    let mut queue = RecordingQueue::default();
    queue.update(listed(&marks, &[10, 20]));
    assert!(queue.on_unreadable(marks[0], NOW).is_some());
    assert_eq!(current(&queue, NOW), Some((marks[1], false)));
    assert_eq!(current(&queue, NOW + ASIDE_FOR), Some((marks[0], true)));
    assert!(
        queue.on_unreadable(marks[0], NOW + ASIDE_FOR).is_none(),
        "said once"
    );
}

#[test]
fn a_file_written_again_needs_a_new_id() {
    let marks = marks(1);
    let mut queue = RecordingQueue::default();
    let another = |queue: &RecordingQueue| {
        queue
            .current(NOW)
            .map(|(recording, _)| (recording.another, recording.safe_bytes))
    };
    queue.update(listed(&marks, &[10]));
    queue.on_safe(marks[0], 10, true);
    queue.update(listed(&marks, &[4]));
    assert_eq!(another(&queue), Some((true, 0)));
    queue.update(listed(&marks, &[12]));
    assert_eq!(another(&queue), Some((true, 0)), "until it has it");
    queue.on_opened(marks[0], ID);
    assert_eq!(another(&queue), Some((false, 0)));
    queue.on_another_recording(marks[0]);
    assert_eq!(another(&queue), Some((true, 0)));
}

#[test]
fn a_recording_keeps_its_id_until_it_is_another_one() {
    let marks = marks(2);
    let mut queue = RecordingQueue::default();
    queue.update(listed(&marks, &[10, 20]));
    assert_eq!(queue.without_id(), marks);
    queue.on_id(marks[0], ID);
    assert_eq!(queue.without_id(), marks[1..]);
    queue.update(listed(&marks, &[15, 20]));
    assert_eq!(queue.recordings()[0].id, Some(ID), "it grew");
    // Written again: its old id must not name it, and only opening it draws a new one.
    queue.update(listed(&marks, &[5, 20]));
    assert_eq!(queue.recordings()[0].id, None);
    assert_eq!(queue.without_id(), marks[1..]);
    queue.on_opened(marks[0], ID);
    queue.on_another_recording(marks[0]);
    assert_eq!(queue.recordings()[0].id, None);
}
