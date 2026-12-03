//! Row assembly, export and windowed reads.
//!
//! Split out of `workbook` when that file passed 2500 lines. This is the part that
//! touches every row, so it is also the part most likely to change.

use super::*;
use crate::workbook::journal::RowRef;
use crate::workbook::rows::Run;

/// Materialise `base + journal` into `output`.
///
/// One streaming pass over the base file: no per-row seeking, no memory that
/// grows with the file. Cells are rewritten only where an edit touches them, and
/// the write-side encoding is UTF-8 (documented; the base stays untouched).
pub fn export(
    base: &Path,
    ops: &[Op],
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
) -> io::Result<ExportSummary> {
    export_quotes(
        base,
        ops,
        output,
        delimiter,
        crate::csv_reader::QuoteStyle::Rfc4180,
        tx,
    )
}

/// Same as [`export`], with an explicit quote style for the base file.
pub fn export_quotes(
    base: &Path,
    ops: &[Op],
    output: &Path,
    delimiter: Delimiter,
    quotes: QuoteStyle,
    tx: &ProgressSender,
) -> io::Result<ExportSummary> {
    export_selected(
        base,
        ops,
        output,
        delimiter,
        quotes,
        ExportOptions::default(),
        tx,
    )
}

/// Export with full control: which rows survive, and which columns are written.
///
/// `columns: None` writes the whole layout; `Some(&["id","amount"])` writes those
/// columns in that order. Selecting during the export avoids a second pass over the
/// data — `columns` followed by `edit export` reads everything twice.
/// What to write, beyond the sheet itself.
///
/// Grouped rather than added as parameters: three booleans-worth of "which rows, which
/// columns" reads better as one value, and the next option does not change a signature
/// every caller has to touch.
#[derive(Clone, Copy, Default)]
pub struct ExportOptions<'a> {
    /// Keep only rows that satisfy this predicate.
    pub only: Option<&'a crate::filter::CompiledSet>,
    /// Write only these columns, in this order.
    pub columns: Option<&'a [String]>,
    /// Stop early when this is cancelled; partial output is removed by the caller's job.
    pub cancel: Option<&'a crate::types::CancelToken>,
}

pub fn export_selected(
    base: &Path,
    ops: &[Op],
    output: &Path,
    delimiter: Delimiter,
    quotes: QuoteStyle,
    options: ExportOptions<'_>,
    tx: &ProgressSender,
) -> io::Result<ExportSummary> {
    let ExportOptions { only, cancel, .. } = options;
    let delim = delimiter.byte();
    let base_columns = base_header(base, delimiter)?;
    if base_columns.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the base file has no header",
        ));
    }
    let layout = column_layout(ops, &base_columns)?;
    let columns: Vec<String> = layout.iter().map(|(n, _)| n.clone()).collect();
    // Which output columns to write, resolved once.
    let selected: Option<Vec<usize>> = match options.columns {
        None => None,
        Some(names) => {
            let mut slots = Vec::with_capacity(names.len());
            for name in names {
                match columns.iter().position(|c| c == name) {
                    Some(slot) => slots.push(slot),
                    None => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!(
                                "cannot export column '{name}': it is not in this sheet (have: {})",
                                columns.join(", ")
                            ),
                        ))
                    }
                }
            }
            Some(slots)
        }
    };
    // The row map needs the real base length when rows are inserted. With an unknown
    // length, an insert anchored past a delete can sit behind a phantom base slot and
    // the export's "physical rows exhausted" break never reaches it. Deletes alone do
    // not need the count, so the common path keeps the sentinel and skips the index.
    let base_rows = if ops.iter().any(|op| matches!(op, Op::InsertRows { .. })) {
        let index =
            match crate::index::SparseIndex::load(&crate::index::SparseIndex::sidecar_path(base)) {
                Ok(idx) if idx.matches(base) => idx,
                _ => crate::index::SparseIndex::build(base, crate::index::DEFAULT_INTERVAL)?,
            };
        index.data_rows()
    } else {
        u64::MAX
    };
    let sheet = compile(ops, base_rows);
    let edits = &sheet.edits;
    let map = &sheet.map;
    let compiled = compile_formulas_at(base, ops, &columns)?;
    let refs = &compiled.refs;
    let plan = ColumnPlan::build(ops, &base_columns, &layout, &compiled);

    tx.send(ProgressEvent::PhaseStart {
        phase: "Exporting edits".into(),
        total_bytes: std::fs::metadata(base).map(|m| m.len()).unwrap_or(0),
    })
    .ok();

    let written: Vec<usize> = match &selected {
        Some(slots) => slots.clone(),
        None => (0..columns.len()).collect(),
    };
    let spec = RowSpec {
        delim,
        only,
        written: &written,
    };
    let header: Vec<String> = written.iter().map(|i| columns[*i].clone()).collect();
    let summary_columns = header.clone();
    let mut out = BufWriter::with_capacity(8 * 1024 * 1024, File::create(output)?);
    let header_fields: Vec<&str> = header.iter().map(String::as_str).collect();
    crate::encoding::keep_bom(&mut out, base)?;
    out.write_all(join_csv_line(&header_fields, delim).as_bytes())?;

    let keep: Vec<Option<usize>> = layout.iter().map(|(_, idx)| *idx).collect();

    let reader_bytes = encoding::open_decoded(base)?;
    let mut records = RecordReader::new_with(
        BufReader::with_capacity(8 * 1024 * 1024, reader_bytes),
        8 * 1024 * 1024,
        quotes,
    );
    let mut record = Vec::with_capacity(64 * 1024);
    if !records.next_record(&mut record)? {
        return Ok(ExportSummary::default());
    }

    let mut summary = ExportSummary {
        columns: summary_columns.clone(),
        ..Default::default()
    };
    let mut physical: u64 = 0;
    let mut logical: u64 = 0;
    // History for formulas that look backwards. Its size depends on the lag
    // distance and the number of such columns, never on the row count.
    let needs = plan.row_needs();
    let state = if needs.is_empty() {
        None
    } else {
        let mut state = crate::formula::RowState::new(needs.clone());
        if !needs.aggregates.is_empty() || !needs.filtered.is_empty() {
            // One pre-pass over the base file gives every row the same totals; see
            // formula::totals for why the journal is not included here.
            let totals = crate::formula::column_totals(base, delimiter, quotes, &needs)?;
            state.set_totals(totals.plain);
            state.set_filtered(totals.filtered);
            state.set_bounds(totals.bounds);
            state.set_squares(totals.squares);
            state.set_sets(totals.sets);
            state.set_blanks(totals.blanks);
        }
        Some(state)
    };
    // A formula that is the same on every row (a whole-column aggregate, say) can still
    // ride the byte-copy path: write the row's original bytes and append the one computed
    // cell. Editing a cell forces the pipeline, as does any formula that reads a column.
    let constant_tail = constant_tail_cells(&plan, &columns, refs, state.as_ref());
    let mut pipeline = RowPipeline::new(&columns, &keep, edits, &plan, refs, state);

    // A row the journal does not touch can be copied as bytes: no cell ever has to
    // become an owned String. On a 782-column file the pipeline cost 40 s for 2.5 GB
    // (all of it allocation), while a byte-level pass runs at four times the rate.
    let touches = edits.row_touches();
    let plan_is_plain = plan.formulas.iter().all(Option::is_none)
        && plan.literals.iter().all(Option::is_none)
        && plan.splits.is_empty();
    let writes_every_column = selected.is_none();
    // A verbatim copy keeps the input's bytes, which is only faithful when the input
    // already quotes the way this tool writes: RFC 4180 or not at all. A backslash file
    // is re-emitted as RFC — that normalisation is part of the export contract.
    let quoting_matches_output = matches!(quotes, QuoteStyle::Rfc4180 | QuoteStyle::None);
    let fast_path = (plan_is_plain || constant_tail.is_some())
        && writes_every_column
        && only.is_none()
        && quoting_matches_output;

    loop {
        // A cancelled export stops between rows; the caller deletes the partial file,
        // because a half-written export that looks complete is worse than none.
        if cancel.is_some_and(|token| token.is_cancelled()) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "the export was cancelled",
            ));
        }
        // Which logical row sits at `logical`? Ask the map so inserted blocks and
        // deleted ranges are handled by the same code path as normal rows.
        match map.row(logical) {
            None => break,
            Some(RowRef::Virtual { id, cells }) => {
                if write_row(
                    &mut out,
                    &mut pipeline,
                    &cells,
                    RowId::Virtual(id),
                    logical,
                    &spec,
                )? {
                    summary.rows += 1;
                }
                logical += 1;
            }
            Some(RowRef::Base(target)) => {
                // Skip base rows that were deleted, then read the target one.
                while physical <= target {
                    if !records.next_record(&mut record)? {
                        physical = u64::MAX;
                        break;
                    }
                    physical += 1;
                }
                if physical == u64::MAX {
                    break;
                }
                if fast_path && !touches.needs_pipeline(RowId::Base(target)) {
                    // Byte-for-byte: the original quoting and spacing are preserved,
                    // which is also the most faithful "copy" possible.
                    let mut end = record.len();
                    while end > 0 && matches!(record[end - 1], b'\n' | b'\r') {
                        end -= 1;
                    }
                    out.write_all(&record[..end])?;
                    if let Some(cells) = constant_tail.as_ref().filter(|c| !c.is_empty()) {
                        // join_csv_line terminates the line itself.
                        out.write_all(&[delim])?;
                        let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
                        out.write_all(join_csv_line(&refs, delim).as_bytes())?;
                    } else {
                        out.write_all(b"\n")?;
                    }
                    summary.rows += 1;
                    logical += 1;
                    continue;
                }
                let cells = parse_csv_record_with(
                    String::from_utf8_lossy(&record).trim_end_matches(['\n', '\r']),
                    delim,
                    quotes,
                );
                if write_row(
                    &mut out,
                    &mut pipeline,
                    &cells,
                    RowId::Base(target),
                    logical,
                    &spec,
                )? {
                    summary.rows += 1;
                }
                logical += 1;
            }
        }
    }

    // Anything still in the file but not addressed by the map is unreachable;
    // report it rather than silently dropping rows.
    out.flush()?;
    summary.bytes = std::fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    tx.send(ProgressEvent::PhaseDone {
        phase: "Exporting edits".into(),
    })
    .ok();
    Ok(summary)
}

/// Assembles an output row: base values, then edits, then derived columns.
///
/// Export and window reads each used to have their own copy of this. When `lag` was
/// added it had to be written twice, and the two copies disagreed about history:
/// export kept it, window reads did not. One implementation, one place to change.
pub struct RowPipeline<'a> {
    columns: &'a [String],
    keep: &'a [Option<usize>],
    edits: &'a CellEdits,
    plan: &'a ColumnPlan,
    refs: &'a crate::formula::Refs,
    /// History for `lag` and `running_total`. `None` in window reads, which start
    /// mid-file and have no earlier rows to consult.
    state: Option<crate::formula::RowState>,
}

impl<'a> RowPipeline<'a> {
    pub fn new(
        columns: &'a [String],
        keep: &'a [Option<usize>],
        edits: &'a CellEdits,
        plan: &'a ColumnPlan,
        refs: &'a crate::formula::Refs,
        state: Option<crate::formula::RowState>,
    ) -> Self {
        Self {
            columns,
            keep,
            edits,
            plan,
            refs,
            state,
        }
    }

    /// Build one row.
    pub fn row(&mut self, base_cells: &[String], id: RowId, row_number: u64) -> Vec<String> {
        let mut cells: Vec<String> = Vec::with_capacity(self.columns.len());
        for (idx, column) in self.columns.iter().enumerate() {
            let raw = match self.keep.get(idx).copied().flatten() {
                Some(base_idx) => base_cells.get(base_idx).cloned().unwrap_or_default(),
                None => String::new(),
            };
            let value = match self.edits.cell(id, column) {
                // An explicit edit to a piece wins over what the split would derive.
                Some(v) => v.to_string(),
                // A range fill is bulk; a precise edit always beats it.
                None if self.edits.fill_for(id, column).is_some() => {
                    self.edits.fill_for(id, column).unwrap().to_string()
                }
                None => match self.plan.split_piece(idx) {
                    // Pieces come from the base text, not from the possibly-edited cell:
                    // editing `first` must not erase `last`.
                    Some((by, piece, base_index)) => base_cells
                        .get(base_index)
                        .map_or_else(String::new, |text| split_piece(text, by, piece)),
                    None => self.edits.substitute(column, &raw),
                },
            };
            cells.push(value);
        }
        self.edits.apply_blocks(self.columns, id, &mut cells);
        self.edits.apply_rules(self.columns, &mut cells);

        if let Some(state) = self.state.as_mut() {
            // A running total includes the current row, so the sums are folded in
            // before evaluation; the row is remembered afterwards, so `lag(col, 1)`
            // sees the row before this one and not this one.
            let row = as_map(self.columns, &cells);
            state.observe_sums(&row);
            self.plan
                .apply(self.columns, &mut cells, self.refs, row_number, Some(state));
            let row = as_map(self.columns, &cells);
            state.push_row(&row);
        } else {
            // Window reads start mid-file: the rows before were never read, so the
            // formulas report #VALUE! rather than pretending this is row one.
            self.plan
                .apply(self.columns, &mut cells, self.refs, row_number, None);
        }
        cells
    }
}

/// One piece of a split, with the last piece keeping the remainder.
fn split_piece(text: &str, by: &str, piece: usize) -> String {
    let pieces: Vec<&str> = text.split(by).collect();
    if piece + 1 >= pieces.len() && pieces.len() > 1 {
        pieces[piece..].join(by)
    } else {
        pieces.get(piece).copied().unwrap_or("").to_string()
    }
}

/// Export, optionally keeping only rows that satisfy `only`.
pub fn export_filtered(
    base: &Path,
    ops: &[Op],
    output: &Path,
    delimiter: Delimiter,
    quotes: QuoteStyle,
    only: Option<&crate::filter::CompiledSet>,
    tx: &ProgressSender,
) -> io::Result<ExportSummary> {
    export_selected(
        base,
        ops,
        output,
        delimiter,
        quotes,
        ExportOptions {
            only,
            columns: None,
            cancel: None,
        },
        tx,
    )
}

/// Contiguous runs of rows that match a filter, as `(at, count)` pairs.
///
/// Used by "delete everything that matches": the journal stores ranges (like every
/// other row operation), so the deleted rows are identified once, when the edit is
/// made, and replaying the journal later needs no scanning.
pub fn runs_matching(
    base: &Path,
    ops: &[Op],
    filter: &str,
    delimiter: Delimiter,
) -> io::Result<Vec<(u64, u64)>> {
    let pager = Pager::open(base, ops, delimiter)?;
    let columns = pager.columns().to_vec();
    let spec = crate::filter::FilterSpec::parse(filter)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let set = crate::filter::FilterSet::single(spec)
        .compile(&columns)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;

    let total = pager.total();
    let mut runs: Vec<(u64, u64)> = Vec::new();
    let mut at = 0u64;
    while at < total {
        let window = pager.page(at, 2_000)?;
        for (offset, row) in window.rows.iter().enumerate() {
            if !set.holds(row) {
                continue;
            }
            let index = at + offset as u64;
            match runs.last_mut() {
                // Consecutive matches extend the run instead of starting a new one.
                Some((start, count)) if *start + *count == index => *count += 1,
                _ => runs.push((index, 1)),
            }
        }
        at += 2_000;
    }
    Ok(runs)
}

/// Find the Nth data row whose cells contain `needle`, applying the journal.
///
/// "Look at it, then change it" is one workflow, and copying a row number from a viewer
/// into an edit is where people miscount. This returns the 0-based logical row so the
/// caller can hand it straight to an edit.
pub fn find_row(
    base: &Path,
    ops: &[Op],
    needle: &str,
    columns: Option<&[String]>,
    case_sensitive: bool,
    nth: u64,
    delimiter: Delimiter,
) -> io::Result<Option<u64>> {
    let pager = Pager::open(base, ops, delimiter)?;
    let total = pager.total();
    let haystack = if case_sensitive {
        needle.to_string()
    } else {
        needle.to_lowercase()
    };
    let mut seen: u64 = 0;
    let mut at: u64 = 0;
    while at < total {
        let window = pager.page(at, 2_000)?;
        for (offset, row) in window.rows.iter().enumerate() {
            let hit = row.iter().enumerate().any(|(slot, cell)| {
                let named = window.columns.get(slot);
                let allowed = match columns {
                    None => true,
                    Some(names) => named.is_some_and(|n| names.iter().any(|want| want == n)),
                };
                if !allowed {
                    return false;
                }
                if case_sensitive {
                    cell.contains(&haystack)
                } else {
                    cell.to_lowercase().contains(&haystack)
                }
            });
            if hit {
                seen += 1;
                if seen == nth {
                    return Ok(Some(at + offset as u64));
                }
            }
        }
        at += 2_000;
    }
    Ok(None)
}

/// Assemble one row and write it, unless a predicate rejects it.
/// Everything the row writer needs that is the same for every row.
struct RowSpec<'a> {
    delim: u8,
    only: Option<&'a crate::filter::CompiledSet>,
    written: &'a [usize],
}

/// The rendered cells of a formula tail that is identical on every row, or `None` when
/// any formula reads the current row (or the layout is not "base columns, then formulas").
fn constant_tail_cells(
    plan: &ColumnPlan,
    columns: &[String],
    refs: &crate::formula::Refs,
    state: Option<&crate::formula::RowState>,
) -> Option<Vec<String>> {
    if plan.literals.iter().any(Option::is_some) || !plan.splits.is_empty() {
        return None;
    }
    let first = plan.formulas.iter().position(Option::is_some)?;
    if plan.formulas.len() != columns.len() {
        return None;
    }
    let mut cells = Vec::new();
    let empty = std::collections::HashMap::new();
    for formula in &plan.formulas[first..] {
        let formula = formula.as_ref()?;
        if !formula.is_row_constant() {
            return None;
        }
        cells.push(
            formula
                .eval_stateful(&empty, columns, refs, 1, state)
                .render(),
        );
    }
    // Only a suffix of extra columns: the raw row already covers the base ones.
    if first + cells.len() != plan.formulas.len() {
        return None;
    }
    Some(cells)
}

fn write_row(
    out: &mut impl Write,
    pipeline: &mut RowPipeline<'_>,
    base_cells: &[String],
    id: RowId,
    row_number: u64,
    spec: &RowSpec<'_>,
) -> io::Result<bool> {
    // The predicate sees the finished row: edits and formulas applied, so a filter on
    // a computed column behaves the way the spreadsheet does.
    let cells = pipeline.row(base_cells, id, row_number);
    if spec.only.is_some_and(|set| !set.holds(&cells)) {
        return Ok(false);
    }
    // The filter saw the whole row; the file gets the selected columns.
    let fields: Vec<&str> = spec
        .written
        .iter()
        .filter_map(|slot| cells.get(*slot).map(String::as_str))
        .collect();
    out.write_all(join_csv_line(&fields, spec.delim).as_bytes())?;
    Ok(true)
}

/// Column name → value, the shape formula evaluation wants.
fn as_map(columns: &[String], cells: &[String]) -> HashMap<String, String> {
    columns
        .iter()
        .zip(cells.iter())
        .map(|(c, v)| (c.clone(), v.clone()))
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportSummary {
    pub rows: u64,
    pub bytes: u64,
    pub columns: Vec<String>,
}

// ---- windowed reads ----

/// One window of the edited sheet, ready to render.
#[derive(Clone, Debug, Default)]
pub struct Window {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Stable identity of each row in `rows`, parallel to it.
    ///
    /// A front-end that keeps a selection across inserts and deletes needs a key that
    /// is not "the fourth row": row identity is exactly that key, and it is what edits
    /// are stored against.
    pub keys: Vec<RowId>,
    /// Logical row count after the journal is applied.
    pub total: u64,
}

/// Logical row count after the journal is applied.
///
/// Needs the base row count, which comes from the sparse index (built once,
/// reused from the sidecar). The `u64::MAX` sentinel inside [`RowMap`] must never
/// reach a caller: it is an implementation detail of "the file is open-ended".
pub fn logical_rows(base: &Path, ops: &[Op]) -> io::Result<u64> {
    let sidecar = crate::index::SparseIndex::sidecar_path(base);
    let index = match crate::index::SparseIndex::load(&sidecar) {
        Ok(idx) if idx.matches(base) => idx,
        _ => crate::index::SparseIndex::build(base, crate::index::DEFAULT_INTERVAL)?,
    };
    Ok(RowMap::build(ops, index.data_rows()).len())
}

/// Read `count` logical rows starting at `start`, applying edits.
///
/// The base file is read only where the window lands: with a row index that is
/// one or two seeks, without one it is a single sequential pass. Memory is
/// bounded by the window, not the file — the point of the whole design.
/// A sheet opened for repeated paging.
///
/// `window()` does the expensive setup — index, column layout, formula compilation —
/// on every call, which is fine for one request and wasteful for a pager that walks
/// the file. `Pager` does it once and then reads pages.
pub struct Pager {
    base: std::path::PathBuf,
    index: crate::index::SparseIndex,
    columns: Vec<String>,
    keep: Vec<Option<usize>>,
    map: crate::workbook::RowMap,
    edits: crate::workbook::CellEdits,
    plan: ColumnPlan,
    refs: crate::formula::Refs,
    delim: u8,
    empty: bool,
}

impl Pager {
    pub fn open(base: &Path, ops: &[Op], delimiter: Delimiter) -> io::Result<Self> {
        let delim = delimiter.byte();
        let base_columns = base_header(base, delimiter)?;
        if base_columns.is_empty() {
            return Ok(Self {
                base: base.to_path_buf(),
                index: crate::index::SparseIndex::default(),
                columns: Vec::new(),
                keep: Vec::new(),
                map: crate::workbook::RowMap::default(),
                edits: crate::workbook::CellEdits::default(),
                plan: ColumnPlan::default(),
                refs: crate::formula::Refs::default(),
                delim,
                empty: true,
            });
        }
        let layout = column_layout(ops, &base_columns)?;
        let columns: Vec<String> = layout.iter().map(|(n, _)| n.clone()).collect();
        let sidecar = crate::index::SparseIndex::sidecar_path(base);
        let index = match crate::index::SparseIndex::load(&sidecar) {
            Ok(idx) if idx.matches(base) => idx,
            _ => {
                // Save what we just built: without this, every page of a big file pays
                // the scan again, and the next process pays it from scratch.
                let idx = crate::index::SparseIndex::build(base, crate::index::DEFAULT_INTERVAL)?;
                idx.save(&sidecar).ok();
                idx
            }
        };
        let sheet = compile(ops, index.data_rows());
        let compiled = compile_formulas_at(base, ops, &columns)?;
        let plan = ColumnPlan::build(ops, &base_columns, &layout, &compiled);
        Ok(Self {
            base: base.to_path_buf(),
            index,
            columns,
            keep: layout.iter().map(|(_, idx)| *idx).collect(),
            map: sheet.map,
            edits: sheet.edits,
            plan,
            refs: compiled.refs,
            delim,
            empty: false,
        })
    }

    /// The logical→physical map, for callers that resolve row identities.
    pub fn map(&self) -> &RowMap {
        &self.map
    }

    pub fn total(&self) -> u64 {
        self.map.len()
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    /// Read one page, with history pre-rolled when the formulas need it.
    pub fn page(&self, start: u64, count: u64) -> io::Result<Window> {
        if self.empty {
            return Ok(Window::default());
        }
        let needs = self.plan.row_needs();
        let (pre_roll, state) = if needs.is_empty() || !needs.running.is_empty() {
            (0, None)
        } else {
            let look_back = needs.max_lag() as u64;
            let first = start.saturating_sub(look_back);
            (
                start.saturating_sub(first),
                Some(crate::formula::RowState::new(needs)),
            )
        };
        let mut pipeline = RowPipeline::new(
            &self.columns,
            &self.keep,
            &self.edits,
            &self.plan,
            &self.refs,
            state,
        );
        if pre_roll > 0 {
            for run in self
                .map
                .physical_runs(start.saturating_sub(pre_roll), pre_roll)
            {
                self.visit(run, &mut pipeline, None, None)?;
            }
        }
        let mut rows = Vec::new();
        let mut keys = Vec::new();
        for run in self.map.physical_runs(start, count) {
            self.visit(run, &mut pipeline, Some(&mut rows), Some(&mut keys))?;
        }
        Ok(Window {
            columns: self.columns.clone(),
            rows,
            keys,
            total: self.map.len(),
        })
    }

    fn visit(
        &self,
        run: Run,
        pipeline: &mut RowPipeline<'_>,
        mut out: Option<&mut Vec<Vec<String>>>,
        mut keys: Option<&mut Vec<RowId>>,
    ) -> io::Result<()> {
        match run {
            Run::Base {
                physical,
                len,
                logical,
            } => {
                let records = self.index.read_rows(&self.base, physical, len)?;
                for (i, record) in records.iter().enumerate() {
                    let cells = parse_csv_record(
                        String::from_utf8_lossy(record).trim_end_matches(['\n', '\r']),
                        self.delim,
                    );
                    let id = RowId::Base(physical + i as u64);
                    let row = pipeline.row(&cells, id, logical + i as u64);
                    if let Some(out) = out.as_deref_mut() {
                        out.push(row);
                    }
                    if let Some(keys) = keys.as_deref_mut() {
                        keys.push(id);
                    }
                }
            }
            Run::Virtual {
                id,
                logical,
                rows: virtual_rows,
            } => {
                for (i, cells) in virtual_rows.iter().enumerate() {
                    let row = pipeline.row(cells, RowId::Virtual(id), logical + i as u64);
                    if let Some(out) = out.as_deref_mut() {
                        out.push(row);
                    }
                    if let Some(keys) = keys.as_deref_mut() {
                        keys.push(RowId::Virtual(id));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Resolve stable row keys to their current rows.
///
/// Returns `(logical row, key, cells)` in the order the keys were given, skipping keys
/// that no longer exist (a deleted row is gone, not an error). Each lookup is a window
/// read, so a handful of keys costs a handful of seeks.
pub fn rows_by_keys(
    base: &Path,
    ops: &[Op],
    delimiter: Delimiter,
    keys: &[RowId],
) -> io::Result<Vec<(u64, RowId, Vec<String>)>> {
    let pager = Pager::open(base, ops, delimiter)?;
    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        let logical = match pager.map().logical_of(*key) {
            Some(logical) => logical,
            None => continue,
        };
        let window = pager.page(logical, 1)?;
        if let Some(row) = window.rows.into_iter().next() {
            out.push((logical, *key, row));
        }
    }
    Ok(out)
}

pub fn window(
    base: &Path,
    ops: &[Op],
    start: u64,
    count: u64,
    delimiter: Delimiter,
) -> io::Result<Window> {
    // Formula columns are evaluated on read. A page that lands on the same
    // file+journal+window should not pay for that twice; the key includes the
    // journal ops and the base file's size/mtime, so an edit or a fresh export
    // invalidates it automatically.
    let key = window_cache_key(base, ops, start, count, delimiter);
    if let Ok(cache) = window_cache().lock() {
        if let Some(window) = cache.get(&key) {
            WINDOW_CACHE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Ok(window.clone());
        }
    }
    WINDOW_CACHE_MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let window = Pager::open(base, ops, delimiter)?.page(start, count)?;
    if let Ok(mut cache) = window_cache().lock() {
        if cache.len() >= WINDOW_CACHE_CAPACITY {
            cache.clear();
        }
        cache.insert(key, window.clone());
    }
    Ok(window)
}

const WINDOW_CACHE_CAPACITY: usize = 64;
static WINDOW_CACHE_HITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static WINDOW_CACHE_MISSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn window_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, Window>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Window>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn referenced_sheet_stamp(base: &Path, ops: &[Op]) -> String {
    let directory = base.parent().unwrap_or_else(|| Path::new("."));
    let mut stamps = Vec::new();
    for op in ops {
        let formula = match op {
            Op::AddColumn { formula, .. } => formula,
            Op::AddColumnAt {
                source: ColumnSource::Formula(formula),
                ..
            } => formula,
            Op::SetColumnFormula { formula, .. } => formula,
            _ => continue,
        };
        let Ok(parsed) = crate::formula::Formula::parse(formula) else {
            continue;
        };
        for (sheet, _, _) in parsed.sheet_references() {
            let path = if Path::new(&sheet).is_absolute() {
                std::path::PathBuf::from(&sheet)
            } else {
                directory.join(&sheet)
            };
            let metadata = std::fs::metadata(&path).ok();
            let len = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = metadata
                .and_then(|m| m.modified().ok())
                .and_then(|d| d.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            stamps.push(format!("{sheet}\u{1f}{len}\u{1f}{modified}"));
        }
    }
    stamps.sort();
    stamps.dedup();
    stamps.join("\u{1e}")
}

fn window_cache_key(
    base: &Path,
    ops: &[Op],
    start: u64,
    count: u64,
    delimiter: Delimiter,
) -> String {
    let metadata = std::fs::metadata(base).ok();
    let len = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
    let modified = metadata
        .and_then(|m| m.modified().ok())
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{}\u{1f}{len}\u{1f}{modified}\u{1f}{}\u{1f}{delimiter:?}\u{1f}{start}\u{1f}{count}",
        base.display(),
        ops.len(),
        delimiter = delimiter
    ) + &format!("{:?}", ops)
        + "\u{1f}"
        + &referenced_sheet_stamp(base, ops)
}

/// Cache hits/misses since the process started, for diagnostics and tests.
#[allow(dead_code)]
pub fn window_cache_stats() -> (u64, u64) {
    (
        WINDOW_CACHE_HITS.load(std::sync::atomic::Ordering::Relaxed),
        WINDOW_CACHE_MISSES.load(std::sync::atomic::Ordering::Relaxed),
    )
}

/// Test/diagnostic hook: clear the read-window cache and reset its counters.
#[allow(dead_code)]
pub fn clear_window_cache() {
    if let Ok(mut cache) = window_cache().lock() {
        cache.clear();
    }
    WINDOW_CACHE_HITS.store(0, std::sync::atomic::Ordering::Relaxed);
    WINDOW_CACHE_MISSES.store(0, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
mod window_cache_tests {
    use super::*;

    /// The cache counters are global (they are what production reads), so two tests that
    /// take a "before" and an "after" sample can interleave and see each other's hits.
    /// This lock makes the sampling exclusive; it does not change what is measured.
    static CACHE_SAMPLING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn exclusive() -> std::sync::MutexGuard<'static, ()> {
        CACHE_SAMPLING
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn temp(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("csvx_cache_{tag}_{nanos}"));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn a_window_is_reused_and_invalidated_by_data_or_journal() {
        let _sample = exclusive();
        let dir = temp("window");
        let base = dir.join("t.csv");
        std::fs::write(&base, "id,amount\n1,10\n2,20\n").unwrap();
        clear_window_cache();
        let ops = vec![Op::AddColumn {
            name: "double".into(),
            formula: "amount * 2".into(),
        }];
        let first = window(&base, &ops, 0, 2, Delimiter::Comma).unwrap();
        let (hits_before, _misses) = window_cache_stats();
        let index = first.columns.iter().position(|c| c == "double").unwrap();
        assert_eq!(first.rows[0][index], "20");
        let second = window(&base, &ops, 0, 2, Delimiter::Comma).unwrap();
        let (hits_after, _misses) = window_cache_stats();
        assert!(hits_after > hits_before);
        assert_eq!(second.rows[1][index], "40");

        // A file change and a journal change both produce a different key.
        std::fs::write(&base, "id,amount\n1,10\n2,20\n3,30\n").unwrap();
        let after = window(&base, &ops, 0, 2, Delimiter::Comma).unwrap();
        assert_eq!(after.total, 3);
        let ops2 = vec![Op::AddColumn {
            name: "double".into(),
            formula: "amount * 3".into(),
        }];
        let journal = window(&base, &ops2, 0, 1, Delimiter::Comma).unwrap();
        let index = journal.columns.iter().position(|c| c == "double").unwrap();
        assert_eq!(journal.rows[0][index], "30");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_edit_and_undo_invalidate_the_plain_window() {
        let dir = temp("edit-undo");
        let base = dir.join("t.csv");
        std::fs::write(&base, "id,amount\n1,10\n2,20\n").unwrap();
        clear_window_cache();
        let mut sheet = crate::sheet::Sheet::open(&base, Default::default()).unwrap();
        let first = sheet.window(0, 2).unwrap();
        assert_eq!(first.rows[0][1], "10");
        sheet
            .apply(Op::SetCell {
                row: 0,
                column: "amount".into(),
                value: "99".into(),
            })
            .unwrap();
        let edited = sheet.window(0, 2).unwrap();
        assert_eq!(
            edited.rows[0][1], "99",
            "an edit must bypass the cached page"
        );
        sheet.undo().unwrap();
        let undone = sheet.window(0, 2).unwrap();
        assert_eq!(undone.rows[0][1], "10", "undo must bypass the cached page");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_referenced_sheet_change_invalidates_the_window() {
        let dir = temp("sheet-ref");
        let base = dir.join("orders.csv");
        let referenced = dir.join("customers.csv");
        std::fs::write(&base, "id\n1\n2\n").unwrap();
        std::fs::write(&referenced, "id,name\n1,Alice\n2,Bob\n").unwrap();
        clear_window_cache();
        let ops = vec![Op::AddColumn {
            name: "customer".into(),
            formula: "ref(\"customers.csv\", \"id\", \"name\")".into(),
        }];
        let first = window(&base, &ops, 0, 2, Delimiter::Comma).unwrap();
        let index = first.columns.iter().position(|c| c == "customer").unwrap();
        assert_eq!(first.rows[0][index], "Alice");
        let hit = window(&base, &ops, 0, 2, Delimiter::Comma).unwrap();
        assert_eq!(hit.rows[1][index], "Bob");
        std::fs::write(&referenced, "id,name\n1,Carol\n2,Dave\n").unwrap();
        let after = window(&base, &ops, 0, 2, Delimiter::Comma).unwrap();
        assert_eq!(
            after.rows[0][index], "Carol",
            "a referenced sheet change must invalidate the page"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    #[ignore = "timing probe; run with --ignored --nocapture"]
    fn cached_formula_window_hit_is_under_two_milliseconds() {
        let dir = temp("timing");
        let base = dir.join("t.csv");
        let mut text = String::from("id,amount\n");
        for i in 0..500 {
            text.push_str(&format!("{i},{}\n", i * 10));
        }
        std::fs::write(&base, text).unwrap();
        clear_window_cache();
        let ops = vec![Op::AddColumn {
            name: "double".into(),
            formula: "amount * 2".into(),
        }];
        let _ = window(&base, &ops, 0, 50, Delimiter::Comma).unwrap();
        let mut worst = std::time::Duration::ZERO;
        for _ in 0..100 {
            let started = std::time::Instant::now();
            let _ = window(&base, &ops, 0, 50, Delimiter::Comma).unwrap();
            worst = worst.max(started.elapsed());
        }
        println!(
            "formula_window_cache_hit_worst_ms={:.3}",
            worst.as_secs_f64() * 1000.0
        );
        assert!(
            worst < std::time::Duration::from_millis(2),
            "cached window hit took {worst:?}"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}

#[cfg(test)]
mod window_history_tests {
    use super::*;

    fn temp(tag: &str) -> std::path::PathBuf {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("csvs_window_{tag}_{nanos}_{seq}"));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn a_window_can_answer_lag_by_reading_the_rows_before_it() {
        let dir = temp("lag");
        let base = dir.join("t.csv");
        let mut text = String::from("day,amount\n");
        for i in 1..=10 {
            text.push_str(&format!("{i},{}\n", i * 10));
        }
        std::fs::write(&base, &text).unwrap();
        let ops = vec![Op::AddColumn {
            name: "prev".to_string(),
            formula: "lag(amount)".to_string(),
        }];

        // Rows are 0-based here: `start = 5` is the 6th data row (day 6, amount 60),
        // whose previous row is day 5 (amount 50).
        let win = window(&base, &ops, 5, 2, Delimiter::Comma).unwrap();
        assert_eq!(win.rows.len(), 2);
        let prev_index = win.columns.iter().position(|c| c == "prev").unwrap();
        assert_eq!(
            win.rows[0][prev_index], "50",
            "window should see the row before it"
        );
        assert_eq!(win.rows[1][prev_index], "60");

        // A window at the very start has no previous row and says so.
        let win = window(&base, &ops, 0, 1, Delimiter::Comma).unwrap();
        assert_eq!(win.rows[0][prev_index], "#VALUE!");

        // `lag(amount, 3)` starting at the 6th row needs the 3rd row before it.
        let ops = vec![Op::AddColumn {
            name: "three".to_string(),
            formula: "lag(amount, 3)".to_string(),
        }];
        let win = window(&base, &ops, 5, 1, Delimiter::Comma).unwrap();
        let idx = win.columns.iter().position(|c| c == "three").unwrap();
        assert_eq!(
            win.rows[0][idx], "30",
            "lag 3 before the 6th row is the 3rd row"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn running_totals_still_need_a_full_pass_and_say_so() {
        let dir = temp("running");
        let base = dir.join("t.csv");
        std::fs::write(&base, "day,amount\n1,10\n2,20\n3,30\n4,40\n").unwrap();
        let ops = vec![Op::AddColumn {
            name: "total".to_string(),
            formula: "running_total(amount)".to_string(),
        }];
        let win = window(&base, &ops, 2, 2, Delimiter::Comma).unwrap();
        let idx = win.columns.iter().position(|c| c == "total").unwrap();
        // Not showing 30 and 70 (which would look right but be a window-local sum).
        assert_eq!(win.rows[0][idx], "#VALUE!");
        assert_eq!(win.rows[1][idx], "#VALUE!");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod cancel_tests {
    use super::*;
    use crate::types::{CancelToken, ProgressEvent};

    fn sheet() -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "csvs_export_cancel_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("t.csv");
        let mut text = String::from("id,city\n");
        for i in 0..50 {
            text.push_str(&format!("{i},C{}\n", i % 5));
        }
        std::fs::write(&base, text).unwrap();
        (base, dir)
    }

    /// A token cancelled before the loop starts must stop the export at the first row,
    /// not after the file. This is the wiring test: the check exists and is reached.
    #[test]
    fn a_cancelled_token_stops_the_export() {
        let (base, dir) = sheet();
        let out = dir.join("out.csv");
        let token = CancelToken::new();
        token.cancel();
        let (tx, _rx) = std::sync::mpsc::channel::<ProgressEvent>();
        let result = export_selected(
            &base,
            &[],
            &out,
            Delimiter::Comma,
            QuoteStyle::Rfc4180,
            ExportOptions {
                only: None,
                columns: None,
                cancel: Some(&token),
            },
            &tx,
        );
        match result {
            Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::Interrupted, "{e}"),
            Ok(summary) => panic!("export finished despite a cancelled token: {summary:?}"),
        }
        std::fs::remove_dir_all(dir).ok();
    }

    /// An aggregate column is the same on every row, so the export may copy each row's
    /// bytes and append one cell. The quoted newline must survive that shortcut.
    #[test]
    fn a_constant_formula_column_keeps_the_original_row_bytes() {
        let dir = std::env::temp_dir().join(format!(
            "csvs_export_const_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("t.csv");
        std::fs::write(&base, "city,note,amount\nA,\"one\ntwo\",10\nB,plain,20\n").unwrap();
        let out = dir.join("out.csv");
        let ops = vec![Op::AddColumn {
            name: "total".to_string(),
            formula: "sum(amount)".to_string(),
        }];
        let (tx, _rx) = std::sync::mpsc::channel::<ProgressEvent>();
        export(&base, &ops, &out, Delimiter::Comma, &tx).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        std::fs::remove_dir_all(dir).ok();
        assert_eq!(
            text, "city,note,amount,total\nA,\"one\ntwo\",10,30\nB,plain,20,30\n",
            "the aggregate column must be appended without re-rendering the row"
        );
    }

    /// An insert anchored past a delete must still be exported. With an unknown base
    /// length the map used to leave a phantom base slot before the inserted row and the
    /// export stopped at EOF before writing it.
    #[test]
    fn an_insert_after_a_delete_is_exported() {
        let dir = std::env::temp_dir().join(format!(
            "csvs_export_insert_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("t.csv");
        std::fs::write(&base, "city,amount\nA,1\nB,2\nC,3\n").unwrap();
        let out = dir.join("out.csv");
        let ops = vec![
            Op::DeleteRows { at: 1, count: 1 },
            Op::InsertRows {
                at: 3,
                rows: vec![vec!["d".into(), "4".into()]],
            },
        ];
        let (tx, _rx) = std::sync::mpsc::channel::<ProgressEvent>();
        export(&base, &ops, &out, Delimiter::Comma, &tx).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        std::fs::remove_dir_all(dir).ok();
        assert_eq!(text, "city,amount\nA,1\nC,3\nd,4\n");
    }

    /// The same export without a token writes everything: cancelling is opt-in, not a
    /// behaviour change for existing callers.
    #[test]
    fn an_uncancelled_export_finishes() {
        let (base, dir) = sheet();
        let out = dir.join("out.csv");
        let token = CancelToken::new();
        let (tx, _rx) = std::sync::mpsc::channel::<ProgressEvent>();
        let summary = export_selected(
            &base,
            &[],
            &out,
            Delimiter::Comma,
            QuoteStyle::Rfc4180,
            ExportOptions {
                only: None,
                columns: None,
                cancel: Some(&token),
            },
            &tx,
        )
        .unwrap();
        assert_eq!(summary.rows, 50);
        std::fs::remove_dir_all(dir).ok();
    }

    /// A structural edit sequence must look the same through the window and through the
    /// exported file. The insert-after-delete bug slipped past the targeted tests, so this
    /// compares the two read paths across a spread of generated op sequences.
    #[test]
    fn export_matches_the_window_across_structural_edits() {
        let dir = std::env::temp_dir().join(format!(
            "csvs_export_equiv_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("t.csv");
        let mut text = String::from("city,amount,note\n");
        for i in 0..40u64 {
            text.push_str(&format!("C{},{},plain\n", i % 5, i * 7));
        }
        std::fs::write(&base, text).unwrap();

        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for case in 0..24u64 {
            let total = 40u64;
            let del_at = 1 + next() % (total - 2);
            let del_count = 1 + next() % 3;
            // Anchor the insert from just before the delete to well past it; one case in
            // three appends at the original end, which is exactly where the old
            // unknown-base-length map left a phantom slot.
            let ins_at = if case % 3 == 0 {
                total
            } else {
                1 + next() % total
            };
            let set_at = 1 + next() % total;
            let ops = vec![
                Op::DeleteRows {
                    at: del_at,
                    count: del_count,
                },
                Op::InsertRows {
                    at: ins_at,
                    rows: vec![vec![
                        "INS".to_string(),
                        format!("{case}"),
                        "new".to_string(),
                    ]],
                },
                Op::SetCell {
                    row: set_at - 1,
                    column: "city".to_string(),
                    value: format!("S{case}"),
                },
            ];
            let win = window(&base, &ops, 0, 200, Delimiter::Comma).unwrap();
            let out = dir.join(format!("out{case}.csv"));
            let (tx, _rx) = std::sync::mpsc::channel::<ProgressEvent>();
            export(&base, &ops, &out, Delimiter::Comma, &tx).unwrap();
            let exported = std::fs::read_to_string(&out).unwrap();
            let mut lines = exported.lines();
            let header = lines.next().unwrap();
            assert_eq!(header, win.columns.join(","), "case {case}: header drifted");
            let rows: Vec<Vec<String>> = lines.map(|line| parse_csv_record(line, b',')).collect();
            assert_eq!(rows.len(), win.rows.len(), "case {case}: row count drifted");
            for (row, expected) in rows.iter().zip(&win.rows) {
                assert_eq!(row, expected, "case {case}: a row differs");
            }
        }
        std::fs::remove_dir_all(dir).ok();
    }
}
