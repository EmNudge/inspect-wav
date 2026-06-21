use binrw::BinRead;
use std::fmt::Debug;

// The outer container. A normal WAV starts with 'RIFF'; files larger than 4 GB
// use the 'RF64' variant (RIFF64), where this size field is set to 0xFFFFFFFF
// and the real sizes live in a following 'ds64' chunk.
#[derive(Debug, BinRead)]
pub struct RiffChunk {
    #[br(map = |s: [u8; 4]| String::from_utf8_lossy(&s).into_owned())]
    pub form_type: String,

    pub file_size: u32,

    #[br(map = |s: [u8; 4]| String::from_utf8_lossy(&s).into_owned())]
    pub wave_ident: String,
}

impl RiffChunk {
    pub fn is_rf64(&self) -> bool {
        self.form_type == "RF64"
    }
}

// The 'ds64' chunk replaces the 32-bit sizes for RF64 files with 64-bit ones.
#[derive(Debug, BinRead)]
#[br(magic = b"ds64")]
pub struct Ds64Chunk {
    pub chunk_size: u32,
    // real size of the whole RF64 container
    pub riff_size: u64,
    // real size of the 'data' chunk
    pub data_size: u64,
    // total number of samples
    pub sample_count: u64,
    // number of entries in the chunk-size table that follows
    pub table_length: u32,

    #[br(count = table_length)]
    pub table: Vec<Ds64TableEntry>,
}

#[derive(Debug, BinRead)]
pub struct Ds64TableEntry {
    #[br(map = |s: [u8; 4]| String::from_utf8_lossy(&s).into_owned())]
    pub chunk_id: String,
    pub chunk_size: u64,
}
