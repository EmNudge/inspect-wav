use binrw::BinRead;
use std::fmt::Debug;

// The 'inst' chunk describes how the waveform should be used by an instrument /
// sampler: the base note, fine tuning, gain, and the playable key/velocity range.
// https://www.recordingblogs.com/wiki/instrument-chunk-of-a-wave-file
#[derive(Debug, BinRead)]
#[br(magic = b"inst")]
pub struct InstChunk {
    pub chunk_size: u32,
    // MIDI note number (0-127)
    pub unshifted_note: u8,
    // fine tuning in cents (-50..=50)
    pub fine_tune: i8,
    // gain in decibels
    pub gain: i8,
    pub low_note: u8,
    pub high_note: u8,
    pub low_velocity: u8,
    pub high_velocity: u8,

    // tolerate any trailing/padding bytes so the next chunk stays aligned
    #[br(count = chunk_size.saturating_sub(7), align_after = 2)]
    #[allow(dead_code)]
    pub rest: Vec<u8>,
}
