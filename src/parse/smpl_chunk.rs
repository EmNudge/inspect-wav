use binrw::BinRead;
use std::fmt::Debug;

// The 'smpl' chunk describes how a sampler should play the audio: the MIDI note
// it is tuned to, fine pitch, and any loop regions.
// https://www.recordingblogs.com/wiki/sample-chunk-of-a-wave-file
#[derive(Debug, BinRead)]
#[br(magic = b"smpl")]
#[allow(dead_code)] // several fields are parsed for completeness but not displayed
pub struct SmplChunk {
    pub chunk_size: u32,
    pub manufacturer: u32,
    pub product: u32,
    // duration of one sample in nanoseconds (1 / sample_rate, expressed in ns)
    pub sample_period: u32,
    // MIDI note number the sample is tuned to (60 = middle C)
    pub midi_unity_note: u32,
    // fraction of a semitone of fine tuning (0x80000000 == 50 cents)
    pub midi_pitch_fraction: u32,
    pub smpte_format: u32,
    pub smpte_offset: u32,
    pub num_sample_loops: u32,
    pub sampler_data: u32,

    #[br(count = num_sample_loops)]
    pub loops: Vec<SampleLoop>,

    // any manufacturer-specific bytes trailing the loops
    #[br(count = sampler_data, align_after = 2)]
    pub extra: Vec<u8>,
}

#[derive(Debug, BinRead)]
pub struct SampleLoop {
    pub id: u32,
    // 0 = forward, 1 = ping-pong, 2 = backward
    pub loop_type: u32,
    // start/end positions in samples
    pub start: u32,
    pub end: u32,
    #[allow(dead_code)]
    pub fraction: u32,
    // number of times to loop (0 = infinite)
    pub play_count: u32,
}
