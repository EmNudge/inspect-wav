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
use print_utils::{get_rows_string, print_analysis_section, print_position};

use crossterm::{
    event::{self, KeyCode, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    prelude::{CrosstermBackend, Terminal},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Bar, BarChart, BarGroup, Block, Borders, Paragraph},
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

// One top-level chunk as the TUI sees it: a label for the bar, its on-disk
// footprint (for proportional sizing), and a pre-rendered detail view.
struct ChunkEntry {
    label: String,
    size: u64,
    detail: String,
}

// Strip SGR (color) escape sequences so the colored Display output can be shown
// inside a ratatui Paragraph, which renders raw text only.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for n in chars.by_ref() {
                if n == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

// Bar height for a chunk. Sizes span orders of magnitude (a 4-byte `fact` next
// to a multi-MB `data`), so we scale logarithmically to keep small chunks
// visible. Scaled up by 10 for finer integer resolution against BarChart::max.
fn bar_height(size: u64) -> u64 {
    ((size.max(1) as f64).log2() * 10.0).round() as u64 + 1
}

// Human-readable byte size shown on top of each bar.
fn format_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} B", n)
    } else {
        format!("{:.1} {}", v, UNITS[i])
    }
}

fn display_in_tui(cursor: &mut Cursor<&Vec<u8>>, file_len: u64) -> Result<()> {
    let (riff, effective_size, ds64_data_size, ds64) = read_header(cursor)?;

    // The RIFF/RF64 + WAVE header occupies the first 12 bytes before any chunk.
    let mut entries = vec![ChunkEntry {
        label: riff.form_type.clone(),
        size: 12,
        detail: strip_ansi(&format!("{}", riff)),
    }];
    if let Some(ds64) = &ds64 {
        entries.push(ChunkEntry {
            label: "ds64".into(),
            size: ds64.chunk_size as u64,
            detail: strip_ansi(&format!("{}", ds64)),
        });
    }

    // Hold on to fmt/data/fact so we can attach the derived analysis afterwards.
    let mut fmt: Option<FmtChunk> = None;
    let mut data: Option<DataChunk> = None;
    let mut fact: Option<FactChunk> = None;
    let mut data_idx: Option<usize> = None;

    while (cursor.position() - 8) < effective_size {
        if let Ok(c) = cursor.read_le::<FmtChunk>() {
            entries.push(ChunkEntry { label: "fmt".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
            fmt = Some(c);
        } else if let Ok(c) = cursor.read_le::<FactChunk>() {
            entries.push(ChunkEntry { label: "fact".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
            fact = Some(c);
        } else if let Ok(c) = cursor.read_le_args::<DataChunk>((ds64_data_size,)) {
            entries.push(ChunkEntry { label: "data".into(), size: c.data_size, detail: strip_ansi(&format!("{}", c)) });
            data_idx = Some(entries.len() - 1);
            data = Some(c);
        } else if let Ok(c) = cursor.read_le::<CueChunk>() {
            entries.push(ChunkEntry { label: "cue".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
        } else if let Ok(c) = cursor.read_le::<SmplChunk>() {
            entries.push(ChunkEntry { label: "smpl".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
        } else if let Ok(c) = cursor.read_le::<InstChunk>() {
            entries.push(ChunkEntry { label: "inst".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
        } else if let Ok(c) = cursor.read_le::<BextChunk>() {
            entries.push(ChunkEntry { label: "bext".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
        } else if let Ok(c) = cursor.read_le::<ListInfoChunk>() {
            entries.push(ChunkEntry { label: "list".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
        } else if let Ok(c) = cursor.read_le::<ID3v2Chunk>() {
            entries.push(ChunkEntry { label: "id3".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
        } else if let Ok(c) = cursor.read_le::<UnknownChunk>() {
            entries.push(ChunkEntry { label: "unknown".into(), size: c.chunk_size as u64, detail: strip_ansi(&format!("{}", c)) });
        } else {
            // Truncated or mislabeled file: stop rather than crash.
            break;
        }
    }

    // Attach the derived Analysis + Validation to the data chunk (or, lacking
    // one, the fmt chunk) — that's where duration/stats are most relevant.
    if let Some(fmt) = &fmt {
        let (summary, checks) = build_analysis(fmt, data.as_ref(), fact.as_ref(), effective_size, file_len);
        let mut text = String::from("\n");
        text.push_str("Analysis\n");
        text.push_str(&strip_ansi(&get_rows_string(summary)));
        text.push_str("\n\nValidation\n");
        text.push_str(&strip_ansi(&get_rows_string(checks)));

        let target = data_idx
            .or_else(|| entries.iter().position(|e| e.label == "fmt"))
            .unwrap_or(0);
        entries[target].detail.push_str(&text);
    }

    let palette = [
        Color::Cyan,
        Color::Green,
        Color::Yellow,
        Color::Magenta,
        Color::Blue,
        Color::Red,
    ];
    let mut selected = 0usize;
    let mut scroll = 0u16;

    stdout().execute(EnterAlternateScreen)?;
    enable_raw_mode()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    terminal.clear()?;

    loop {
        terminal.draw(|frame| {
            // Reserve a help line at the bottom, then split the rest into the
            // full-height graph (left) and a tall detail column (right).
            let outer = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(0), Constraint::Length(1)])
                .split(frame.size());
            let main = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
                .split(outer[0]);
            let chart_area = main[0];
            let detail_area = main[1];
            let help_area = outer[1];

            // --- chunk size graph (one bar per chunk, log-scaled height) ---
            let bar_block = Block::default()
                .borders(Borders::ALL)
                .title("Chunks (bar height ∝ log size)");
            let inner = bar_block.inner(chart_area);
            let n = entries.len() as u16;
            let gap = 1u16;
            let bar_width = if n > 0 {
                (inner.width.saturating_sub((n.saturating_sub(1)) * gap) / n).clamp(4, 14)
            } else {
                4
            };
            let max_height = entries.iter().map(|e| bar_height(e.size)).max().unwrap_or(1);
            let bars: Vec<Bar> = entries
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let bar_style = if i == selected {
                        Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(palette[i % palette.len()])
                    };
                    let label_style = if i == selected {
                        Style::default().fg(Color::Black).bg(Color::White).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::Gray)
                    };
                    Bar::default()
                        .value(bar_height(e.size))
                        .text_value(format_bytes(e.size))
                        .label(Line::styled(e.label.clone(), label_style))
                        .style(bar_style)
                        .value_style(bar_style)
                })
                .collect();
            let chart = BarChart::default()
                .block(bar_block)
                .data(BarGroup::default().bars(&bars))
                .bar_width(bar_width)
                .bar_gap(gap)
                .max(max_height);
            frame.render_widget(chart, chart_area);

            // --- detail of the selected chunk (right-hand column) ---
            let sel = &entries[selected];
            let title = format!(" {} — {} bytes ({} of {}) ", sel.label, sel.size, selected + 1, entries.len());
            let detail = Paragraph::new(sel.detail.clone())
                .block(Block::default().borders(Borders::ALL).title(title))
                .scroll((scroll, 0));
            frame.render_widget(detail, detail_area);

            // --- help line ---
            let help = Paragraph::new("  ← →  select chunk    ↑ ↓  scroll    q  quit")
                .style(Style::default().fg(Color::DarkGray));
            frame.render_widget(help, help_area);
        })?;

        if event::poll(std::time::Duration::from_millis(16))? {
            if let event::Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Left => {
                        selected = selected.saturating_sub(1);
                        scroll = 0;
                    }
                    KeyCode::Right => {
                        if selected + 1 < entries.len() {
                            selected += 1;
                        }
                        scroll = 0;
                    }
                    KeyCode::Up => scroll = scroll.saturating_sub(1),
                    KeyCode::Down => scroll = scroll.saturating_add(1),
                    _ => {}
                }
            }
        }
    }

    stdout().execute(LeaveAlternateScreen)?;
    disable_raw_mode()?;

    Ok(())
}

// A table of (label, value) rows ready for rendering.
type Rows = Vec<(String, String)>;

// Build the derived Analysis (summary + sample stats) and Validation rows shared
// by the stdout and TUI views.
fn build_analysis(
    fmt: &FmtChunk,
    data: Option<&DataChunk>,
    fact: Option<&FactChunk>,
    effective_size: u64,
    file_len: u64,
) -> (Rows, Rows) {
    let mut summary = analysis::summary_rows(fmt, data, fact);
    if let Some(data) = data {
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

    let checks = analysis::validate(fmt, data, effective_size, file_len)
        .into_iter()
        .map(|c| {
            let mark = if c.ok { "OK" } else { "MISMATCH" };
            (format!("[{}] {}", mark, c.label), c.detail)
        })
        .collect();

    (summary, checks)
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
        let (summary, checks) =
            build_analysis(fmt, data.as_ref(), fact.as_ref(), effective_size, file_len);
        print_analysis_section("Analysis", summary);
        print_analysis_section("Validation", checks);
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
        display_in_tui(&mut cursor, file_len)?;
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
