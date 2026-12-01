//! File-order-preserving sort of a sheet, used to answer "which file row is the Nth
//! row of a sorted view".
//!
//! The HTTP layer asked DuckDB for `file_row_number` first; the bundled engine rejects
//! that option (`The file_row_number option is not supported by this reader`), so the
//! mapping is computed here instead. The comparison has to match what the engine does,
//! or the numbers would describe a different order than the page the user sees: a value
//! that parses as a number is compared numerically, everything else lexicographically.

use std::cmp::Ordering;
use std::fs::File;
use std::io::{self, BufReader};

use crate::csv_reader::{parse_csv_record_with, resolve_column, RecordReader};
use crate::filter::{matches, FilterSpec};
use crate::types::Delimiter;

/// One sort key: the column's position in the header and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortKey {
    pub column: usize,
    pub descending: bool,
}

/// A cell read for sorting: the text itself plus its numeric reading, if any.
#[derive(Clone, Debug)]
struct Sortable {
    text: String,
    number: Option<f64>,
}

fn sortable(cell: &str) -> Sortable {
    let trimmed = cell.trim();
    Sortable {
        text: trimmed.to_string(),
        number: if trimmed.is_empty() {
            None
        } else {
            trimmed.parse::<f64>().ok()
        },
    }
}

fn compare(a: &Sortable, b: &Sortable, descending: bool) -> Ordering {
    let base = match (a.number, b.number) {
        (Some(left), Some(right)) => left.partial_cmp(&right).unwrap_or(Ordering::Equal),
        // A column the engine typed as text stays text: numbers in it sort as strings.
        _ => a.text.cmp(&b.text),
    };
    if descending {
        base.reverse()
    } else {
        base
    }
}

/// 0-based file rows of `limit` rows starting at `offset`, in sorted-view order.
///
/// `keys` is evaluated left to right; equal keys keep file order (the sort is stable),
/// which is also how a page of ties reads in the grid.
pub fn ordered_rows(
    path: &std::path::Path,
    delimiter: Delimiter,
    keys: &[SortKey],
    specs: &[FilterSpec],
    limit: usize,
    offset: usize,
) -> io::Result<Vec<u64>> {
    if keys.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "at least one sort key is required",
        ));
    }
    let file = File::open(path)?;
    let mut reader = RecordReader::new(BufReader::new(file), 256 * 1024);
    let mut record: Vec<u8> = Vec::new();
    if !reader.next_record(&mut record)? {
        return Ok(Vec::new());
    }
    let delim = delimiter.byte();
    let header = parse_csv_record_with(
        String::from_utf8_lossy(&record).trim_end_matches(['\r', '\n']),
        delim,
        crate::csv_reader::QuoteStyle::Rfc4180,
    );
    let mut positions: Vec<usize> = Vec::with_capacity(keys.len());
    for key in keys {
        if key.column >= header.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "sort key is outside the header",
            ));
        }
        positions.push(key.column);
    }

    // Filter columns resolve once: a `where` clause and an `order` clause may name
    // different columns, and both index into the same header.
    let mut filters: Vec<(usize, &FilterSpec)> = Vec::with_capacity(specs.len());
    for spec in specs {
        let index = resolve_column(&spec.column, &header).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unknown filter column {:?}", spec.column),
            )
        })?;
        filters.push((index, spec));
    }

    let mut rows: Vec<(Vec<Sortable>, u64)> = Vec::new();
    let mut line: u64 = 0;
    while reader.next_record(&mut record)? {
        let text = String::from_utf8_lossy(&record);
        let text = text.trim_end_matches(['\r', '\n']);
        if text.is_empty() {
            line += 1;
            continue;
        }
        let cells = parse_csv_record_with(text, delim, crate::csv_reader::QuoteStyle::Rfc4180);
        // Every clause must match, the same rule `/filter` uses for `a|b`.
        if !filters
            .iter()
            .all(|(index, spec)| matches(cells.get(*index).map(String::as_str).unwrap_or(""), spec))
        {
            line += 1;
            continue;
        }
        let mut values = Vec::with_capacity(positions.len());
        for position in &positions {
            values.push(sortable(
                cells.get(*position).map(String::as_str).unwrap_or(""),
            ));
        }
        rows.push((values, line));
        line += 1;
    }

    rows.sort_by(|left, right| {
        for (index, key) in keys.iter().enumerate() {
            let ordering = compare(&left.0[index], &right.0[index], key.descending);
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        left.1.cmp(&right.1)
    });

    Ok(rows
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|(_, row)| row)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str, body: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("csvx_orderscan_{}_{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.csv");
        std::fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn numbers_sort_as_numbers_not_as_text() {
        let path = fixture("numbers", "id,amount\n1,500\n2,1000\n3,250\n4,900\n");
        let rows = ordered_rows(
            &path,
            Delimiter::Comma,
            &[SortKey {
                column: 1,
                descending: true,
            }],
            &[],
            4,
            0,
        )
        .unwrap();
        assert_eq!(rows, vec![1, 3, 0, 2], "1000, 900, 500, 250");
        let page = ordered_rows(
            &path,
            Delimiter::Comma,
            &[SortKey {
                column: 1,
                descending: true,
            }],
            &[],
            2,
            2,
        )
        .unwrap();
        assert_eq!(page, vec![0, 2]);
    }

    #[test]
    fn text_sort_is_lexicographic_and_ascending_by_default() {
        let path = fixture("text", "id,city\n1,Puebla\n2,CDMX\n3,Tijuana\n");
        let rows = ordered_rows(
            &path,
            Delimiter::Comma,
            &[SortKey {
                column: 1,
                descending: false,
            }],
            &[],
            3,
            0,
        )
        .unwrap();
        assert_eq!(rows, vec![1, 0, 2], "CDMX, Puebla, Tijuana");
    }

    #[test]
    fn ties_keep_file_order_and_quoted_fields_survive() {
        let path = fixture("ties", "id,city,note\n1,b,\"x,y\"\n2,a,plain\n3,b,\"z\"\n");
        let rows = ordered_rows(
            &path,
            Delimiter::Comma,
            &[SortKey {
                column: 1,
                descending: false,
            }],
            &[],
            3,
            0,
        )
        .unwrap();
        assert_eq!(
            rows,
            vec![1, 0, 2],
            "a first, then the two b rows in file order"
        );
    }

    #[test]
    fn a_filter_narrows_the_rows_before_the_sort() {
        let path = fixture(
            "filtered",
            "id,city,amount\n1,CDMX,500\n2,Puebla,1000\n3,CDMX,250\n4,CDMX,900\n",
        );
        let spec = FilterSpec::parse("city=CDMX").unwrap();
        let rows = ordered_rows(
            &path,
            Delimiter::Comma,
            &[SortKey {
                column: 2,
                descending: true,
            }],
            &[spec],
            3,
            0,
        )
        .unwrap();
        // Puebla is dropped, the rest sort by amount: 900 (row 3), 500 (row 0), 250 (row 2).
        assert_eq!(rows, vec![3, 0, 2]);
    }

    #[test]
    fn a_key_outside_the_header_is_refused() {
        let path = fixture("bad", "id,city\n1,a\n");
        let error = ordered_rows(
            &path,
            Delimiter::Comma,
            &[SortKey {
                column: 5,
                descending: false,
            }],
            &[],
            1,
            0,
        );
        assert!(error.is_err());
    }
}
