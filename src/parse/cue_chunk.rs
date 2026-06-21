use binrw::BinRead;
use std::fmt::Debug;

// The 'cue ' chunk holds a list of cue points (markers) into the audio.
// https://www.recordingblogs.com/wiki/cue-chunk-of-a-wave-file
#[derive(Debug, BinRead)]
#[br(magic = b"cue ")]
pub struct CueChunk {
    pub chunk_size: u32,
    pub num_cue_points: u32,

    #[br(count = num_cue_points)]
    pub cue_points: Vec<CuePoint>,
}

#[derive(Debug, BinRead)]
pub struct CuePoint {
    // unique id used to associate this cue with labels in a LIST/adtl chunk
    pub id: u32,
    // play order position (in samples)
    pub position: u32,
    // chunk id this cue point refers to (usually 'data')
    #[br(map = |x: [u8; 4]| String::from_utf8_lossy(&x).into_owned())]
    pub data_chunk_id: String,
    // byte offset of the start of the containing chunk's data
    #[allow(dead_code)]
    pub chunk_start: u32,
    // byte offset to the start of the block containing the position sample
    #[allow(dead_code)]
    pub block_start: u32,
    // sample offset of the cue point relative to the start of the block
    #[allow(dead_code)]
    pub sample_offset: u32,
}
