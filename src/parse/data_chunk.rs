use binrw::BinRead;
use std::fmt::Debug;

#[derive(Debug, BinRead)]
#[br(magic = b"data", import(rf64_size: Option<u64>))]
pub struct DataChunk {
    pub chunk_size: u32,

    // For RF64 files the 32-bit `chunk_size` is 0xFFFFFFFF and the real length
    // comes from the ds64 chunk. Resolve the effective length up front.
    #[br(calc = if chunk_size == u32::MAX { rf64_size.unwrap_or(chunk_size as u64) } else { chunk_size as u64 })]
    pub data_size: u64,

    #[br(count = data_size, align_after = 2)]
    pub sample_data: Vec<u8>,
}
