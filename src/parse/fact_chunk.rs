use binrw::BinRead;
use std::fmt::Debug;

// If the compression_code is *not* PCM, there is usually a fact chunk.
// For most compressed formats `sample_length` is the number of samples per channel.
#[derive(Debug, BinRead)]
#[br(magic = b"fact")]
pub struct FactChunk {
    pub chunk_size: u32,
    pub sample_length: u32,

    // Some encoders store extra fields after the sample length. Keep them so we
    // round-trip the whole chunk and stay byte-aligned for the next one.
    #[br(count = chunk_size.saturating_sub(4), align_after = 2)]
    #[allow(dead_code)]
    pub rest: Vec<u8>,
}
