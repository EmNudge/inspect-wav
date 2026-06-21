// Higher-level analysis derived from the raw chunks: human-meaningful summary
// values, integrity checks, and statistics computed over the sample data.

use crate::parse::{DataChunk, FactChunk, FmtChunk};

// Canonical 14-byte tail of a KSDATAFORMAT_SUBTYPE GUID (everything after the
// leading 2-byte format code): {0000-0010-8000-00AA00389B71}.
const KS_GUID_TAIL: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

const PCM: u16 = 1;
const IEEE_FLOAT: u16 = 3;
const EXTENSIBLE: u16 = 0xFFFE;

// (mask bit, label) in the canonical WAVEFORMATEXTENSIBLE order.
const SPEAKERS: [(u32, &str); 18] = [
    (0x1, "Front Left"),
    (0x2, "Front Right"),
    (0x4, "Front Center"),
    (0x8, "Low Frequency"),
    (0x10, "Back Left"),
    (0x20, "Back Right"),
    (0x40, "Front Left of Center"),
    (0x80, "Front Right of Center"),
    (0x100, "Back Center"),
    (0x200, "Side Left"),
    (0x400, "Side Right"),
    (0x800, "Top Center"),
    (0x1000, "Top Front Left"),
    (0x2000, "Top Front Center"),
    (0x4000, "Top Front Right"),
    (0x8000, "Top Back Left"),
    (0x10000, "Top Back Center"),
    (0x20000, "Top Back Right"),
];

pub fn channel_layout(mask: u32) -> Vec<&'static str> {
    SPEAKERS
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, name)| *name)
        .collect()
}

/// The effective format code: for WAVEFORMATEXTENSIBLE the real code lives in
/// the extended sub-chunk, otherwise it's the top-level compression code.
pub fn effective_format(fmt: &FmtChunk) -> u16 {
    match (fmt.compression_code, &fmt.extended_fmt_sub_chunk) {
        (EXTENSIBLE, Some(ext)) => ext.compression_code,
        _ => fmt.compression_code,
    }
}

/// The audio bit depth, distinguishing valid bits from the container size.
/// WAV often stores e.g. 24-bit audio left-justified in a 32-bit container; in
/// that case the container size alone overstates the real resolution.
pub fn bit_depth(fmt: &FmtChunk) -> String {
    let container = fmt.bits_per_sample;
    let valid = fmt
        .extended_fmt_sub_chunk
        .as_ref()
        .map(|ext| ext.num_valid_bits)
        // A valid-bits field of 0 means "same as the container".
        .filter(|&v| v != 0 && v != container)
        .unwrap_or(container);

    let kind = match effective_format(fmt) {
        IEEE_FLOAT => "float",
        _ => "int",
    };

    if valid == container {
        format!("{}-bit {}", container, kind)
    } else {
        format!("{}-bit {} in {}-bit container", valid, kind, container)
    }
}

/// Whether the extended-format GUID is a standard KSDATAFORMAT_SUBTYPE.
pub fn guid_is_standard(fmt: &FmtChunk) -> Option<bool> {
    fmt.extended_fmt_sub_chunk
        .as_ref()
        .map(|ext| ext.wav_guid == KS_GUID_TAIL)
}

/// One sample value statistic, normalized to the [-1.0, 1.0] full-scale range.
pub struct SampleStats {
    pub peak: f64,      // largest absolute normalized amplitude
    pub rms: f64,       // root-mean-square amplitude
    pub dc_offset: f64, // mean amplitude
    pub clipped: u64,   // samples sitting at digital full scale
}

impl SampleStats {
    pub fn peak_dbfs(&self) -> f64 {
        amplitude_to_dbfs(self.peak)
    }
    pub fn rms_dbfs(&self) -> f64 {
        amplitude_to_dbfs(self.rms)
    }
}

fn amplitude_to_dbfs(a: f64) -> f64 {
    if a <= 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * a.log10()
    }
}

/// Decode the interleaved sample data into normalized statistics. Returns None
/// for formats we don't know how to interpret (e.g. compressed codecs).
pub fn sample_stats(fmt: &FmtChunk, data: &DataChunk) -> Option<SampleStats> {
    let format = effective_format(fmt);
    let bits = fmt.bits_per_sample;
    let bytes = (bits / 8) as usize;
    if bytes == 0 {
        return None;
    }

    let decode: fn(&[u8]) -> f64 = match (format, bits) {
        (PCM, 8) => |b| (b[0] as f64 - 128.0) / 128.0, // 8-bit PCM is unsigned
        (PCM, 16) => |b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32_768.0,
        (PCM, 24) => |b| {
            // sign-extend 3 bytes into an i32
            let v = ((b[0] as i32) | ((b[1] as i32) << 8) | ((b[2] as i32) << 16)) << 8 >> 8;
            v as f64 / 8_388_608.0
        },
        (PCM, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64 / 2_147_483_648.0,
        (IEEE_FLOAT, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
        (IEEE_FLOAT, 64) => |b| f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        _ => return None,
    };

    let mut peak = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut sum = 0.0_f64;
    let mut clipped = 0_u64;
    let mut count = 0_u64;

    for frame in data.sample_data.chunks_exact(bytes) {
        let v = decode(frame);
        let a = v.abs();
        if a > peak {
            peak = a;
        }
        // within one LSB of full scale counts as clipping
        if a >= 1.0 - 1.0 / (1u64 << (bits.saturating_sub(1)).min(53)) as f64 {
            clipped += 1;
        }
        sum_sq += v * v;
        sum += v;
        count += 1;
    }

    if count == 0 {
        return None;
    }

    Some(SampleStats {
        peak,
        rms: (sum_sq / count as f64).sqrt(),
        dc_offset: sum / count as f64,
        clipped,
    })
}

/// A single integrity finding about the file.
pub struct Check {
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

/// Cross-check the declared header fields against each other and the file size.
pub fn validate(
    fmt: &FmtChunk,
    data: Option<&DataChunk>,
    riff_file_size: u64,
    actual_file_len: u64,
) -> Vec<Check> {
    let mut checks = Vec::new();

    let expected_block = fmt.number_of_channels * (fmt.bits_per_sample / 8);
    checks.push(Check {
        label: "block align".into(),
        ok: expected_block == fmt.block_align,
        detail: format!(
            "channels * bytes/sample = {} vs declared {}",
            expected_block, fmt.block_align
        ),
    });

    let expected_byte_rate = fmt.sample_rate * fmt.block_align as u32;
    checks.push(Check {
        label: "byte rate".into(),
        ok: expected_byte_rate == fmt.byte_rate,
        detail: format!(
            "sample_rate * block_align = {} vs declared {}",
            expected_byte_rate, fmt.byte_rate
        ),
    });

    // RIFF size counts everything after the 8-byte 'RIFF'+size header.
    let expected_riff = actual_file_len.saturating_sub(8);
    checks.push(Check {
        label: "RIFF size vs file".into(),
        ok: riff_file_size == expected_riff,
        detail: format!(
            "declared {} vs file length - 8 = {}",
            riff_file_size, expected_riff
        ),
    });

    if let Some(data) = data {
        if fmt.block_align != 0 {
            let remainder = data.data_size % fmt.block_align as u64;
            checks.push(Check {
                label: "data is whole frames".into(),
                ok: remainder == 0,
                detail: format!(
                    "data_size {} % block_align {} = {}",
                    data.data_size, fmt.block_align, remainder
                ),
            });
        }
    }

    checks
}

/// Format the derived "what does this file actually contain" summary rows.
pub fn summary_rows(
    fmt: &FmtChunk,
    data: Option<&DataChunk>,
    fact: Option<&FactChunk>,
) -> Vec<(String, String)> {
    let mut rows = Vec::new();

    if let Some(data) = data {
        if fmt.byte_rate > 0 {
            let secs = data.data_size as f64 / fmt.byte_rate as f64;
            rows.push(("duration".into(), format_duration(secs)));
        }
        if fmt.block_align > 0 {
            let frames = data.data_size / fmt.block_align as u64;
            rows.push(("total frames (per channel)".into(), frames.to_string()));
            rows.push((
                "total samples".into(),
                (frames * fmt.number_of_channels as u64).to_string(),
            ));
        }
    }

    if let Some(fact) = fact {
        rows.push((
            "fact sample length".into(),
            fact.sample_length.to_string(),
        ));
    }

    rows.push((
        "effective format".into(),
        format!(
            "{} ({})",
            effective_format(fmt),
            crate::parse::get_compression_code_str(effective_format(fmt))
        ),
    ));

    rows.push(("bit depth".into(), bit_depth(fmt)));

    if let Some(ext) = &fmt.extended_fmt_sub_chunk {
        let layout = channel_layout(ext.channel_mask);
        let layout = if layout.is_empty() {
            "(none / unspecified)".to_string()
        } else {
            layout.join(", ")
        };
        rows.push(("channel layout".into(), layout));

        if let Some(std) = guid_is_standard(fmt) {
            rows.push((
                "subtype GUID".into(),
                if std {
                    "standard KSDATAFORMAT_SUBTYPE".into()
                } else {
                    "non-standard / vendor".into()
                },
            ));
        }
    }

    rows
}

fn format_duration(secs: f64) -> String {
    let total_ms = (secs * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    if h > 0 {
        format!("{}h {:02}m {:02}.{:03}s ({:.3}s)", h, m, s, ms, secs)
    } else if m > 0 {
        format!("{}m {:02}.{:03}s ({:.3}s)", m, s, ms, secs)
    } else {
        format!("{}.{:03}s", s, ms)
    }
}
