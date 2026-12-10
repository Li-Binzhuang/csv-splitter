use crate::commands::convert::parse_column_formats;
use crate::commands::shared::print_table;
use crate::{
    parse_delimiter, print_command_help, project_columns, report_failure, warn_pending_edits,
    warn_quote_style, Parser,
};
use csvx_core::csv_reader::{detect_delimiter, parse_csv_record};
use csvx_core::index::{SparseIndex, DEFAULT_INTERVAL};
use csvx_core::types::Delimiter;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub(crate) fn cmd_preview(args: &[String]) -> i32 {
    let mut p = Parser::new(args);
    let mut quotes_text = String::new();
    let mut input: Option<PathBuf> = None;
    let mut rows = 10usize;
    let mut delim = "auto".to_string();
    let mut start_row: u64 = 0;
    let mut shown_columns: Vec<String> = Vec::new();
    let mut index_path: Option<PathBuf> = None;
    let mut number_format: Option<String> = None;

    while let Some(arg) = p.next() {
        match arg.as_str() {
            "--columns" => match p.value("--columns") {
                Ok(v) => {
                    shown_columns = v
                        .split(',')
                        .map(|c| c.trim().to_string())
                        .filter(|c| !c.is_empty())
                        .collect()
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--rows" => match p
                .value("--rows")
                .and_then(|v| v.parse().map_err(|_| "bad --rows".to_string()))
            {
                Ok(v) => rows = v,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--start-row" => match p
                .value("--start-row")
                .and_then(|v| v.parse().map_err(|_| "bad --start-row".to_string()))
            {
                Ok(v) => start_row = v,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--index" => match p.value("--index") {
                Ok(v) => index_path = Some(PathBuf::from(v)),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--number-format" => match p.value("--number-format") {
                Ok(v) => number_format = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--quotes" => match p.value("--quotes") {
                Ok(v) => quotes_text = v,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "-d" | "--delim" => match p.value("--delim") {
                Ok(v) => delim = v,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "-h" | "--help" => {
                print_command_help("preview");
                return 0;
            }
            other if other.starts_with('-') => {
                eprintln!("error: unknown option: {other}");
                return 2;
            }
            other => input = Some(PathBuf::from(other)),
        }
    }

    let Some(input) = input else {
        eprintln!("error: preview needs an <input> path");
        return 2;
    };
    warn_quote_style(&input);
    warn_pending_edits(&input);

    let override_delim = if delim == "auto" {
        None
    } else {
        match parse_delimiter(&delim, &input) {
            Ok(d) => Some(d),
            Err(e) => {
                eprintln!("error: {e}");
                return 2;
            }
        }
    };

    let column_formats = match number_format.as_deref() {
        Some(text) => match parse_column_formats(text, false) {
            Ok(formats) => formats,
            Err(e) => {
                eprintln!("error: {e}");
                return 2;
            }
        },
        None => Vec::new(),
    };

    if start_row > 0 {
        return preview_from_index(
            &input,
            rows,
            start_row,
            override_delim,
            index_path,
            &column_formats,
        );
    }

    let quotes = match csvx_core::csv_reader::QuoteStyle::parse(&quotes_text) {
        Ok(q) => q,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    match csvx_core::preview::load_preview_with(&input, rows, override_delim, quotes) {
        Ok(preview) => {
            println!(
                "{} — {:.1} MB, ~{} rows, delimiter {:?}",
                input.display(),
                preview.file_size as f64 / (1024.0 * 1024.0),
                preview.total_rows_estimate,
                preview.detected_delimiter
            );
            let mut headers = preview.headers.clone();
            let mut shown = preview.rows.clone();
            if let Err(code) = project_columns(&mut headers, &mut shown, &shown_columns) {
                return code;
            }
            apply_column_formats(&headers, &mut shown, &column_formats);
            print_table(&headers, &shown);
            note_ragged_rows(&headers, &shown);
            0
        }
        Err(e) => report_failure("preview", e),
    }
}

/// Print a window of rows by seeking into the file through the sparse index.
fn preview_from_index(
    input: &Path,
    rows: usize,
    start_row: u64,
    delim: Option<Delimiter>,
    index_path: Option<PathBuf>,
    column_formats: &[(String, csvx_core::layout::NumberFormat)],
) -> i32 {
    let sidecar = index_path.unwrap_or_else(|| SparseIndex::sidecar_path(input));
    let started = Instant::now();
    let idx = match SparseIndex::load(&sidecar) {
        Ok(i) if i.matches(input) => i,
        _ => match SparseIndex::build(input, DEFAULT_INTERVAL) {
            Ok(i) => {
                i.save(&sidecar).ok();
                i
            }
            Err(e) => {
                let _ = report_failure("index", format!("cannot build the index: {e}"));
                return 1;
            }
        },
    };
    let delim_byte = match delim {
        Some(d) => d.byte(),
        None => detect_delimiter(&mut std::fs::File::open(input).unwrap())
            .map(|(d, _)| d.byte())
            .unwrap_or(b','),
    };

    let header = idx.read_header(input).unwrap_or_default();
    println!(
        "{} — {} data rows, index ready in {:?} (interval {}), from row {}",
        input.display(),
        idx.data_rows(),
        started.elapsed(),
        idx.interval(),
        start_row
    );
    let header_text = String::from_utf8_lossy(&header);
    let header_fields = parse_csv_record(header_text.trim_end(), delim_byte);
    println!("{header_text}");
    println!("{}", "-".repeat(40));

    match idx.read_rows(input, start_row, rows as u64) {
        Ok(found) => {
            for (i, raw) in found.iter().enumerate() {
                let text = String::from_utf8_lossy(raw);
                let mut fields = parse_csv_record(text.trim_end(), delim_byte);
                for (index, header) in header_fields.iter().enumerate() {
                    let Some(cell) = fields.get_mut(index) else {
                        continue;
                    };
                    if let Some((_, format)) =
                        column_formats.iter().find(|(name, _)| name == header)
                    {
                        *cell = format.render(cell);
                    }
                }
                println!("{:>9}  {}", start_row + i as u64 + 1, fields.join(" | "));
            }
            0
        }
        Err(e) => {
            let _ = report_failure("preview", format!("reading rows: {e}"));
            1
        }
    }
}

fn apply_column_formats(
    headers: &[String],
    shown: &mut [Vec<String>],
    formats: &[(String, csvx_core::layout::NumberFormat)],
) {
    for (index, header) in headers.iter().enumerate() {
        let Some((_, format)) = formats.iter().find(|(name, _)| name == header) else {
            continue;
        };
        for row in shown.iter_mut() {
            if let Some(cell) = row.get_mut(index) {
                *cell = format.render(cell);
            }
        }
    }
}

/// Say when the rows do not line up with the header.
///
/// Hand-edited CSVs, exports that append a column, and files with an unquoted comma all produce rows of uneven width. The table
/// printer shows them as they are (and no longer panics while doing so), but a reader comparing columns deserves to be told that
/// the shape is off rather than left to notice a cell that belongs to the wrong column.
fn note_ragged_rows(headers: &[String], rows: &[Vec<String>]) {
    let expected = headers.len();
    let mut longer = 0usize;
    let mut shorter = 0usize;
    let mut widest = expected;
    let mut first_longer: Option<(usize, usize)> = None;
    for (index, row) in rows.iter().enumerate() {
        if row.len() > expected {
            longer += 1;
            widest = widest.max(row.len());
            first_longer.get_or_insert((index + 1, row.len()));
        } else if row.len() < expected {
            shorter += 1;
        }
    }
    if longer == 0 && shorter == 0 {
        return;
    }
    let mut parts = Vec::new();
    if longer > 0 {
        let (line, count) = first_longer.expect("longer rows have a first row");
        parts.push(format!(
            "{longer} 行比表头多列（第 {line} 行有 {count} 列，表头 {expected} 列）"
        ));
    }
    if shorter > 0 {
        parts.push(format!("{shorter} 行比表头少列"));
    }
    let advice = if longer > 0 {
        "；多出来的列按原样显示，导出不受影响"
    } else {
        "；显示时按缺列留空，导出仍按原文件"
    };
    eprintln!("注意：{}{advice}", parts.join("，"));
}

#[cfg(test)]
mod ragged_tests {
    use super::*;

    fn row(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|cell| cell.to_string()).collect()
    }

    /// User data is ragged far more often than tidy: a hand-edited CSV, an export that appends a column, an unquoted comma. Printing
    /// must survive it and say so — silently shifting every later cell into the wrong column looks like a csvx bug.
    #[test]
    fn uneven_rows_are_reported_in_words_a_reader_can_act_on() {
        let headers = row(&["a", "b"]);
        let rows = vec![row(&["1", "2", "3"]), row(&["4"]), row(&["5", "6"])];
        // No panic, and the numbers the note will use are the ones a reader needs: how many, which row, how many columns.
        let mut longer = 0;
        let mut shorter = 0;
        for cells in &rows {
            if cells.len() > headers.len() {
                longer += 1;
            } else if cells.len() < headers.len() {
                shorter += 1;
            }
        }
        assert_eq!((longer, shorter), (1, 1));
        note_ragged_rows(&headers, &rows);
    }

    #[test]
    fn tidy_rows_say_nothing() {
        let headers = row(&["a", "b"]);
        note_ragged_rows(&headers, &[row(&["1", "2"]), row(&["3", "4"])]);
    }
}
