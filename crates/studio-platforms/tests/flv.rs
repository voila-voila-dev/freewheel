//! The bodies of FLV tags, byte by byte (FLV specification, annex E).

#![allow(clippy::unwrap_used)]

mod support;

use studio_encoding::{Encoded, EncodedKind};
use studio_platforms::flv::{PacketKind, PacketMaker, nal_units, picture_config};

const SEQUENCE: [u8; 5] = [0x67, 100, 0, 31, 0xac];
const PICTURE: [u8; 4] = [0x68, 0xee, 0x3c, 0x80];

#[test]
fn units_are_cut_at_both_lengths_of_start_code() {
    let stream = [
        9, 9, 0, 0, 0, 1, 0x67, 1, 0, 0, 1, 0x68, 2, 0, 0, 0, 1, 0x65, 3, 0, 0,
    ];
    let units: Vec<_> = nal_units(&stream).collect();
    assert_eq!(units, [&[0x67, 1][..], &[0x68, 2], &[0x65, 3]]);
    assert_eq!(nal_units(&[]).count(), 0);
    assert_eq!(nal_units(&[0, 0, 1]).count(), 0);
    assert_eq!(
        nal_units(&[0, 0, 1, 0, 0, 1, 5]).collect::<Vec<_>>(),
        [&[5]]
    );
}

#[test]
fn a_keyframe_says_how_to_decode_what_follows() {
    let config = picture_config(&support::keyframe(10)).unwrap();
    let expected = [
        &[1, 100, 0, 31, 0xff, 0xe1, 0, 5][..],
        &SEQUENCE,
        &[1, 0, 4],
        &PICTURE,
        &[0xfd, 0xf8, 0xf8, 0],
    ]
    .concat();
    assert_eq!(config, expected);
    assert_eq!(picture_config(&support::picture(10)), None);
}

#[test]
fn pictures_and_sounds_become_tags() {
    let mut maker = PacketMaker::default();
    let mut make = |keyframe, decoded_at_us, shown_at_us, bytes: &[u8]| {
        maker.make(&Encoded {
            kind: EncodedKind::Picture {
                shown_at_us,
                keyframe,
            },
            decoded_at_us,
            bytes,
        })
    };
    let first = make(true, 0, 66_666, &support::keyframe(2));
    // Shown 67 ms later; the parameters are not repeated.
    let body = [0x17, 1, 0, 0, 67, 0, 0, 0, 3, 0x65, 0x55, 0x55];
    assert_eq!(first.body, body);
    let PacketKind::Keyframe(config) = &first.kind else {
        unreachable!("a keyframe");
    };
    assert_eq!(config[..6], [0x17, 0, 0, 0, 0, 1]);

    let other = make(false, 33_333, 33_333, &support::picture(1));
    assert_eq!(other.kind, PacketKind::Picture);
    assert_eq!(other.body, [0x27, 1, 0, 0, 0, 0, 0, 0, 2, 0x41, 0x55]);

    let sound = maker.make(&Encoded {
        kind: EncodedKind::Sound,
        decoded_at_us: 5,
        bytes: &[1, 2, 3],
    });
    assert_eq!((sound.kind, sound.decoded_at_us), (PacketKind::Sound, 5));
    assert_eq!(sound.body, [0xaf, 1, 1, 2, 3]);
}
