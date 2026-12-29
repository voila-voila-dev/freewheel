//! Reads what a camera sends to freewheel studio.
//!
//! [`srt::SrtListener`] receives its stream. [`mpeg_ts::TsReader`] takes the bytes as they arrive,
//! whole or damaged, and gives the pictures and the sounds still encoded, each with its time.
//! [`decoding`] makes them pictures and samples.

pub mod decoding;
pub mod mpeg_ts;
pub mod srt;
