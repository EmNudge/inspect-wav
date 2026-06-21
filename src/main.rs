use binrw::{io::Cursor, BinReaderExt};
use color_eyre::eyre::{eyre, Result};
use std::{fs::File, io::Read};

mod analysis;
mod args;
mod parse;
mod print_chunk;
mod print_utils;

use parse::{
    BextChunk, CueChunk, DataChunk, Ds64Chunk, FactChunk, FmtChunk, ID3v2Chunk, InstChunk,
    ListInfoChunk, RiffChunk, SmplChunk, UnknownChunk,
};
use print_utils::{print_analysis_section, print_position};

use crossterm::{
    event::{self, KeyCode, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::{
    layout::Constraint,
    prelude::{CrosstermBackend, Terminal},
    widgets::{Row, Table},
};
use std::io::stdout;

// Read the RIFF header and, for RF64 files, the following ds64 chunk. Returns
// the effective (possibly 64-bit) container size and the real data-chunk size.
fn read_header(cursor: &mut Cursor<&Vec<u8>>) -> Result<(RiffChunk, u64, Option<u64>, Option<Ds64Chunk>)> {
    let riff: RiffChunk = cursor.read_le()?;
    if riff.form_type != "RIFF" && riff.form_type != "RF64" {
        return Err(eyre!("Not a RIFF/RF64 file (got '{}')", riff.form_type));
    }

    let mut effective_size = riff.file_size as u64;
    let mut ds64_data_size = None;
    let mut ds64 = None;

    if riff.is_rf64() {
        let chunk: Ds64Chunk = cursor
            .read_le()
            .map_err(|e| eyre!("RF64 file missing required ds64 chunk: {e}"))?;
        effective_size = chunk.riff_size;
        ds64_data_size = Some(chunk.data_size);
        ds64 = Some(chunk);
    }

    Ok((riff, effective_size, ds64_data_size, ds64))
}

fn display_in_tui(cursor: &mut Cursor<&Vec<u8>>) -> Result<()> {
    let (riff, effective_size, ds64_data_size, ds64) = read_header(cursor)?;
    let mut chunk_names = vec![(riff.form_type.clone(), riff.file_size as u64)];
    if let Some(ds64) = &ds64 {
        chunk_names.push(("ds64".to_string(), ds64.chunk_size as u64));
    }

    while (cursor.position() - 8) < effective_size {
        if let Ok(c) = cursor.read_le::<FmtChunk>() {
            chunk_names.push(("fmt".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le::<FactChunk>() {
            chunk_names.push(("fact".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le_args::<DataChunk>((ds64_data_size,)) {
            chunk_names.push(("data".into(), c.data_size));
        } else if let Ok(c) = cursor.read_le::<CueChunk>() {
            chunk_names.push(("cue".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le::<SmplChunk>() {
            chunk_names.push(("smpl".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le::<InstChunk>() {
            chunk_names.push(("inst".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le::<BextChunk>() {
            chunk_names.push(("bext".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le::<ListInfoChunk>() {
            chunk_names.push(("list".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le::<ID3v2Chunk>() {
            chunk_names.push(("id3".into(), c.chunk_size as u64));
        } else if let Ok(c) = cursor.read_le::<UnknownChunk>() {
            chunk_names.push(("unknown".into(), c.chunk_size as u64));
        } else {
            // Truncated or mislabeled file: stop rather than crash.
            break;
        }
    }

    stdout().execute(EnterAlternateScreen)?;
    enable_raw_mode()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    terminal.clear()?;

    loop {
        terminal.draw(|frame| {
            let area = frame.size();
            let rows = chunk_names
                .iter()
                .map(|(name, size)| Row::new(vec![name.to_string(), size.to_string()]));
            frame.render_widget(
                Table::new(rows, [Constraint::from(10), Constraint::from(10)]),
                area,
            );
        })?;
        if event::poll(std::time::Duration::from_millis(16))? {
            if let event::Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press && key.code == KeyCode::Char('q') {
                    break;
                }
            }
        }
    }

    stdout().execute(LeaveAlternateScreen)?;
    disable_raw_mode()?;

    Ok(())
}

fn display_stdout(cursor: &mut Cursor<&Vec<u8>>, file_len: u64) -> Result<()> {
    println!();

    let (riff, effective_size, ds64_data_size, ds64) = read_header(cursor)?;
    println!("{}", riff);
    print_position(cursor);
    if let Some(ds64) = &ds64 {
        println!("{}", ds64);
        print_position(cursor);
    }

    // Hold on to the format/data/fact chunks so we can analyze them afterwards.
    let mut fmt: Option<FmtChunk> = None;
    let mut data: Option<DataChunk> = None;
    let mut fact: Option<FactChunk> = None;

    while (cursor.position() - 8) < effective_size {
        if let Ok(c) = cursor.read_le::<FmtChunk>() {
            println!("{}", c);
            fmt = Some(c);
        } else if let Ok(c) = cursor.read_le::<FactChunk>() {
            println!("{}", c);
            fact = Some(c);
        } else if let Ok(c) = cursor.read_le_args::<DataChunk>((ds64_data_size,)) {
            println!("{}", c);
            data = Some(c);
        } else if let Ok(c) = cursor.read_le::<CueChunk>() {
            println!("{}", c);
        } else if let Ok(c) = cursor.read_le::<SmplChunk>() {
            println!("{}", c);
        } else if let Ok(c) = cursor.read_le::<InstChunk>() {
            println!("{}", c);
        } else if let Ok(c) = cursor.read_le::<BextChunk>() {
            println!("{}", c);
        } else if let Ok(c) = cursor.read_le::<ListInfoChunk>() {
            println!("{}", c);
        } else if let Ok(c) = cursor.read_le::<ID3v2Chunk>() {
            println!("{}", c);
        } else if let Ok(c) = cursor.read_le::<UnknownChunk>() {
            println!("{}", c);
        } else {
            // Truncated or mislabeled file: stop walking rather than crash, but
            // still surface that the declared size didn't match the contents.
            eprintln!(
                "warning: could not parse a chunk at byte {}; file may be truncated or its declared size is wrong",
                cursor.position()
            );
            break;
        }
        print_position(cursor);
    }

    // Derived analysis: only possible once we've seen the format chunk.
    if let Some(fmt) = &fmt {
        let mut summary = analysis::summary_rows(fmt, data.as_ref(), fact.as_ref());
        if let Some(data) = &data {
            if let Some(stats) = analysis::sample_stats(fmt, data) {
                summary.push(("peak amplitude".into(), format!("{:.4} ({:.2} dBFS)", stats.peak, stats.peak_dbfs())));
                summary.push(("RMS amplitude".into(), format!("{:.4} ({:.2} dBFS)", stats.rms, stats.rms_dbfs())));
                summary.push(("DC offset".into(), format!("{:+.5}", stats.dc_offset)));
                let clip_note = if stats.clipped == 0 {
                    "none".to_string()
                } else {
                    format!("{} samples at full scale", stats.clipped)
                };
                summary.push(("clipping".into(), clip_note));
            } else {
                summary.push((
                    "sample stats".into(),
                    "unsupported format (compressed or non-PCM)".into(),
                ));
            }
        }
        print_analysis_section("Analysis", summary);

        let checks = analysis::validate(fmt, data.as_ref(), effective_size, file_len);
        let check_rows = checks
            .into_iter()
            .map(|c| {
                let mark = if c.ok { "OK" } else { "MISMATCH" };
                (format!("[{}] {}", mark, c.label), c.detail)
            })
            .collect();
        print_analysis_section("Validation", check_rows);
    }

    Ok(())
}

fn main() -> Result<()> {
    let args = args::get_args()?;
    let mut file = File::open(&args.file).unwrap();

    let mut buffer: Vec<u8> = vec![];
    file.read_to_end(&mut buffer).unwrap();
    let file_len = buffer.len() as u64;

    let mut cursor = Cursor::new(&buffer);

    if args.tui {
        display_in_tui(&mut cursor)?;
    } else {
        display_stdout(&mut cursor, file_len)?;
    }

    // Report (rather than panic) if we didn't consume the whole file — this is
    // expected for truncated or malformed inputs an inspector should still open.
    if cursor.position() as usize != buffer.len() {
        eprintln!(
            "warning: parsed {} of {} bytes ({} trailing/unparsed)",
            cursor.position(),
            buffer.len(),
            buffer.len() - cursor.position() as usize
        );
    }

    Ok(())
}
