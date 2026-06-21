use binrw::BinRead;
use std::fmt::Debug;

// Read a fixed-length, null-padded ASCII field into a trimmed String.
fn fixed_str(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim_end().to_string()
}

// The 'bext' (Broadcast Wave Extension / BWF) chunk carries production metadata:
// origination info, a sample-accurate timecode, a UMID and EBU R128 loudness.
// https://tech.ebu.ch/docs/tech/tech3285.pdf
#[derive(Debug, BinRead)]
#[br(magic = b"bext")]
pub struct BextChunk {
    pub chunk_size: u32,

    #[br(map = |b: [u8; 256]| fixed_str(&b))]
    pub description: String,
    #[br(map = |b: [u8; 32]| fixed_str(&b))]
    pub originator: String,
    #[br(map = |b: [u8; 32]| fixed_str(&b))]
    pub originator_reference: String,
    #[br(map = |b: [u8; 10]| fixed_str(&b))]
    pub origination_date: String,
    #[br(map = |b: [u8; 8]| fixed_str(&b))]
    pub origination_time: String,

    // 64-bit sample count since midnight, split across two u32s
    pub time_reference_low: u32,
    pub time_reference_high: u32,

    // BWF version (0, 1, or 2). Loudness fields are only meaningful for v2.
    pub version: u16,

    #[allow(dead_code)]
    pub umid: [u8; 64],

    // EBU R128 loudness, in units of 0.01 (LUFS / LU / dBTP). Only valid for v2.
    pub loudness_value: i16,
    pub loudness_range: i16,
    pub max_true_peak_level: i16,
    #[allow(dead_code)]
    pub max_momentary_loudness: i16,
    #[allow(dead_code)]
    pub max_short_term_loudness: i16,

    #[allow(dead_code)]
    pub reserved: [u8; 180],

    // free-text coding history fills whatever remains of the chunk
    #[br(count = chunk_size.saturating_sub(602), align_after = 2, map = |b: Vec<u8>| fixed_str(&b))]
    pub coding_history: String,
}

impl BextChunk {
    // The full 64-bit timecode reference in samples.
    pub fn time_reference(&self) -> u64 {
        ((self.time_reference_high as u64) << 32) | self.time_reference_low as u64
    }
}
