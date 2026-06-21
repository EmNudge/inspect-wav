use std::fmt::Display;

use crate::parse::{
    get_compression_code_str, BextChunk, CueChunk, DataChunk, Ds64Chunk, FactChunk, FmtChunk,
    ID3v2Chunk, InstChunk, ListInfoChunk, RiffChunk, SmplChunk, UnknownChunk,
};
use crate::print_utils::get_rows_string;
use owo_colors::OwoColorize;

impl Display for RiffChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rows = vec![
            (
                "chunk id",
                format!("'{}'", self.form_type).blue().to_string(),
            ),
            (
                "size of file (in bytes)",
                self.file_size.green().to_string(),
            ),
            ("wave identifier", self.wave_ident.to_string()),
        ];
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for DataChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rows = vec![
            ("chunk id", "'data'".blue().to_string()),
            (
                "size of data chunk (in bytes)",
                self.chunk_size.to_string().green().to_string(),
            ),
            (
                "data... (minimized)",
                format!("[ ...{} items ]", &self.sample_data.len()),
            ),
        ];
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for FmtChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rows = vec![
            ("chunk id", "'fmt '".blue().to_string()),
            (
                "size of fmt chunk (in bytes)",
                self.chunk_size.to_string().green().to_string(),
            ),
            (
                "compression code",
                format!(
                    "{} ({})",
                    self.compression_code,
                    get_compression_code_str(self.compression_code),
                ),
            ),
            ("number of channels", self.number_of_channels.to_string()),
            ("sampling rate", self.sample_rate.to_string()),
            ("byte rate", self.byte_rate.to_string()),
            ("block align", self.block_align.to_string()),
            ("bits per sample", self.bits_per_sample.to_string()),
        ];

        if let Some(extra_bytes) = &self.extra_bytes {
            rows.push(("extra format bytes", extra_bytes.to_string()));
        }

        if let Some(extended_chunk) = &self.extended_fmt_sub_chunk {
            rows.extend(vec![
                (
                    "number of valid bits",
                    extended_chunk.num_valid_bits.to_string(),
                ),
                (
                    "speaker position mask",
                    extended_chunk.channel_mask.to_string(),
                ),
                (
                    "actual compression code",
                    format!(
                        "{} ({})",
                        extended_chunk.compression_code,
                        get_compression_code_str(extended_chunk.compression_code),
                    ),
                ),
                (
                    "WAV GUID",
                    extended_chunk
                        .wav_guid
                        .iter()
                        .map(|b| format!("{:02X}", b))
                        .collect::<Vec<String>>()
                        .join(" "),
                ),
            ]);
        }

        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for ListInfoChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rows = vec![
            ("chunk id".to_string(), "'LIST'".blue().to_string()),
            (
                "size of LIST chunk (in bytes)".to_string(),
                self.chunk_size.to_string().green().to_string(),
            ),
        ];
        let mut text_chunks: Vec<(String, String)> = self
            .data
            .iter()
            .map(|sub_chunk| (sub_chunk.info_id.clone(), sub_chunk.text.clone()))
            .collect();

        rows.append(&mut text_chunks);

        write!(f, "{}", get_rows_string(rows))?;

        Ok(())
    }
}

impl Display for ID3v2Chunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rows = vec![
            ("chunk id", "'id3 '".blue().to_string()),
            (
                "size of id3 chunk (in bytes)",
                self.chunk_size.to_string().green().to_string(),
            ),
            ("major version", self.major_version.to_string()),
            ("minor version", self.minor_version.to_string()),
            ("flags", format!("{:08b}", self.flags)),
            ("size of id3v2 (self reported)", self.id3v2_size.to_string()),
        ];

        if let Some(_xheader) = &self.xheader {
            todo!();
        }

        for tag in &self.tags {
            rows.push(("tag", format!("{}: {}", tag.frame_id, tag.data)));
        }

        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}


impl Display for Ds64Chunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rows = vec![
            ("chunk id", "'ds64'".blue().to_string()),
            ("size of ds64 chunk (in bytes)", self.chunk_size.green().to_string()),
            ("riff size (64-bit)", self.riff_size.to_string()),
            ("data size (64-bit)", self.data_size.to_string()),
            ("sample count", self.sample_count.to_string()),
            ("size table entries", self.table_length.to_string()),
        ];
        for entry in &self.table {
            rows.push(("table entry", format!("{}: {}", entry.chunk_id, entry.chunk_size)));
        }
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for FactChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rows = vec![
            ("chunk id", "'fact'".blue().to_string()),
            ("size of fact chunk (in bytes)", self.chunk_size.green().to_string()),
            ("sample length (per channel)", self.sample_length.to_string()),
        ];
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for CueChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rows = vec![
            ("chunk id".to_string(), "'cue '".blue().to_string()),
            ("size of cue chunk (in bytes)".to_string(), self.chunk_size.green().to_string()),
            ("number of cue points".to_string(), self.num_cue_points.to_string()),
        ];
        for cue in &self.cue_points {
            rows.push((
                format!("cue #{}", cue.id),
                format!("position {} (in '{}')", cue.position, cue.data_chunk_id),
            ));
        }
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for SmplChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rows = vec![
            ("chunk id".to_string(), "'smpl'".blue().to_string()),
            ("size of smpl chunk (in bytes)".to_string(), self.chunk_size.green().to_string()),
            ("MIDI unity note".to_string(), self.midi_unity_note.to_string()),
            ("MIDI pitch fraction".to_string(), self.midi_pitch_fraction.to_string()),
            ("sample period (ns)".to_string(), self.sample_period.to_string()),
            ("number of loops".to_string(), self.num_sample_loops.to_string()),
        ];
        for lp in &self.loops {
            let kind = match lp.loop_type {
                0 => "forward",
                1 => "ping-pong",
                2 => "backward",
                _ => "?",
            };
            rows.push((
                format!("loop #{}", lp.id),
                format!(
                    "{} samples {}..{} ({} plays)",
                    kind, lp.start, lp.end, lp.play_count
                ),
            ));
        }
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for InstChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rows = vec![
            ("chunk id", "'inst'".blue().to_string()),
            ("size of inst chunk (in bytes)", self.chunk_size.green().to_string()),
            ("unshifted note (MIDI)", self.unshifted_note.to_string()),
            ("fine tune (cents)", self.fine_tune.to_string()),
            ("gain (dB)", self.gain.to_string()),
            ("note range", format!("{}..{}", self.low_note, self.high_note)),
            ("velocity range", format!("{}..{}", self.low_velocity, self.high_velocity)),
        ];
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

impl Display for BextChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut rows = vec![
            ("chunk id", "'bext'".blue().to_string()),
            ("size of bext chunk (in bytes)", self.chunk_size.green().to_string()),
            ("description", self.description.clone()),
            ("originator", self.originator.clone()),
            ("originator reference", self.originator_reference.clone()),
            ("origination date", self.origination_date.clone()),
            ("origination time", self.origination_time.clone()),
            ("time reference (samples)", self.time_reference().to_string()),
            ("BWF version", self.version.to_string()),
        ];
        // EBU R128 loudness is only meaningful from version 2 onward.
        if self.version >= 2 {
            rows.push((
                "integrated loudness (LUFS)",
                format!("{:.2}", self.loudness_value as f64 / 100.0),
            ));
            rows.push((
                "loudness range (LU)",
                format!("{:.2}", self.loudness_range as f64 / 100.0),
            ));
            rows.push((
                "max true peak (dBTP)",
                format!("{:.2}", self.max_true_peak_level as f64 / 100.0),
            ));
        }
        if !self.coding_history.is_empty() {
            rows.push(("coding history", self.coding_history.clone()));
        }
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}

fn as_maybe_utf8(bytes: Vec<u8>) -> String {
    let mut result = Vec::new();
    let mut seen_null_byte = false;

    for byte in bytes {
        if byte == 0x00 {
            if !seen_null_byte {
                seen_null_byte = true;
                result.push(byte);
            }
        } else {
            seen_null_byte = false;
            result.push(byte);
        }
    }

    result
        .split(|x| *x == 0)
        .map(|x| String::from_utf8_lossy(x).into_owned())
        .collect::<Vec<String>>()
        .join(&" ...\\0 ".dimmed().to_string())
}

impl Display for UnknownChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rows = vec![
            ("chunk id", format!("{} (unknown)", self.chunk_id)),
            (
                "size of file (in bytes)",
                self.chunk_size.green().to_string(),
            ),
            (
                "data (utf-8 parse attempt)",
                as_maybe_utf8(self.data.clone()),
            ),
        ];
        write!(f, "{}", get_rows_string(rows))?;
        Ok(())
    }
}