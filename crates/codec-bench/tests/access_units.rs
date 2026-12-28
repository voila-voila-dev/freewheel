//! Cutting a stream at its delimiters.

use codec_bench::{Codec, access_units};

#[test]
fn each_delimiter_starts_a_unit() {
    let first = [0, 0, 0, 1, 9, 0xf0, 0, 0, 1, 0x65, 1, 2];
    let second = [0, 0, 1, 9, 0xf0, 0, 0, 1, 0x41, 3];
    let stream = [first.as_slice(), second.as_slice()].concat();
    assert_eq!(
        access_units(&stream, Codec::H264),
        [first.as_slice(), second.as_slice()]
    );
}

#[test]
fn the_codec_decides_what_a_delimiter_is() {
    let stream = [0, 0, 0, 1, 35 << 1, 1, 0x50, 0, 0, 1, 0x26, 1, 7];
    assert_eq!(access_units(&stream, Codec::H265), [stream.as_slice()]);
    assert!(access_units(&stream, Codec::H264).is_empty());
}

#[test]
fn a_stream_without_delimiter_has_no_unit() {
    assert!(access_units(&[], Codec::H264).is_empty());
    assert!(access_units(&[0, 0, 1], Codec::H265).is_empty());
}
