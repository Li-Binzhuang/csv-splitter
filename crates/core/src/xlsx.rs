//! Minimal, dependency-free `.xlsx` writer.
//!
//! Writing a workbook is just a ZIP of XML parts. This module streams the CSV
//! into `xl/worksheets/sheet1.xml` so a large export does not build the whole
//! sheet in memory first. It deliberately does not write formulas, charts or
//! conditional formatting; values and a bold frozen header are enough for the
//! first Excel hand-off.

use crate::encoding::open_decoded;
use crate::types::{Delimiter, ProgressEvent, ProgressSender};
use regex::Regex;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

/// Excel's hard limit for data rows in one worksheet (excluding the header).
pub const MAX_DATA_ROWS: u64 = 1_048_575;

/// Excel's hard limit for rows in one worksheet, including the header row.
pub const MAX_SHEET_ROWS: u64 = MAX_DATA_ROWS + 1;

/// Excel's hard limit for columns in one worksheet.
pub const MAX_COLUMNS: usize = 16_384;

/// One worksheet's input: headers plus rows already in memory.
pub struct Sheet {
    pub name: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// One cell-highlighting rule, rendered as Excel conditional formatting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalRule {
    pub column: String,
    pub operator: String,
    pub value: String,
    pub color: String,
}

/// Excel numeric validation kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericKind {
    Whole,
    Decimal,
    Date,
    Time,
}

/// Bounds for a whole/decimal data validation; either bound may be omitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumericValidation {
    pub kind: NumericKind,
    pub min: Option<String>,
    pub max: Option<String>,
}

/// A list-style Excel data validation (a dropdown of allowed values).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataValidation {
    pub column: String,
    pub values: Vec<String>,
    /// Custom validation formula used instead of the list, e.g. `AND(A2>0,B2<100)`.
    pub formula: Option<String>,
    /// Optional input-message title shown when the cell is selected.
    pub prompt_title: Option<String>,
    /// Optional input-message body shown when the cell is selected.
    pub prompt_message: Option<String>,
    /// Optional error-dialog title shown for an invalid value.
    pub error_title: Option<String>,
    /// Optional error-dialog body shown for an invalid value.
    pub error_message: Option<String>,
    /// Whether an empty cell passes validation.
    pub allow_blank: bool,
    /// Whole/decimal range validation; replaces list/custom when present.
    pub numeric: Option<NumericValidation>,
    /// Error dialog style: stop (default), warning, or information.
    pub error_style: Option<String>,
    /// List source as an Excel range reference, e.g. `$A$2:$A$10`.
    pub list_range: Option<String>,
}

/// Read a worksheet's header names and their Excel number formats.
///
/// This is a metadata read: values are not returned. The header row is parsed
/// from the streamed worksheet so a million-row file does not build a table.
pub fn xlsx_column_formats(
    input: &Path,
    sheet: Option<&str>,
) -> std::io::Result<Vec<(String, Option<crate::layout::NumberFormat>)>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target.clone()
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let styles = read_entry(&mut archive, "xl/styles.xml").unwrap_or_default();
    let style_formats = style_number_formats(&styles);
    let shared = read_entry(&mut archive, "xl/sharedStrings.xml").unwrap_or_default();
    let shared = shared_strings(&shared);
    let date_styles = date_style_map(&styles);
    let date1904 = workbook.contains("date1904=\"1\"") || workbook.contains("date1904=\"true\"");
    let mut header: Option<Vec<String>> = None;
    let mut captured_data = false;
    let mut resolved = false;
    let mut result = Vec::new();
    {
        let mut entry = archive
            .by_name(&normalized)
            .map_err(|error| invalid(&format!("xlsx missing {normalized}: {error}")))?;
        for_each_zip_row(&mut entry, |fragment| {
            let (_, cells) = row_from_fragment(fragment, &shared, &date_styles, date1904)?;
            if header.is_none() {
                header = Some(cells);
                return Ok(());
            }
            if resolved {
                return Ok(());
            }
            let styles = cell_style_indices(fragment);
            let row = column_formats_for(header.as_ref().unwrap(), &styles, &style_formats);
            if has_any_format(&row) {
                resolved = true;
            }
            if !captured_data || resolved {
                result = row;
                captured_data = true;
            }
            Ok(())
        })?;
    }
    let Some(header) = header else {
        return Err(invalid("xlsx worksheet has no header row"));
    };
    if result.is_empty() {
        for name in header {
            result.push((name, None));
        }
    }
    Ok(result)
}

fn cell_style_indices(fragment: &str) -> Vec<usize> {
    let mut styles = Vec::new();
    let mut cursor = 0;
    while let Some(start) = find_tag(fragment, cursor, "<c") {
        let Some(open_end) = fragment[start..].find('>').map(|index| start + index) else {
            break;
        };
        let attrs = &fragment[start + 2..open_end];
        styles.push(
            attr(attrs, "s")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0),
        );
        cursor = open_end + 1;
    }
    styles
}

/// Excel's built-in date/time number-format ids (14..22) with the closest
/// pattern this engine can display; unknown built-ins stay plain.
fn builtin_number_format(id: u32) -> Option<&'static str> {
    match id {
        14..=17 => Some("yyyy-mm-dd"),
        18 | 20 => Some("hh:mm"),
        19 | 21 => Some("hh:mm:ss"),
        22 => Some("yyyy-mm-dd hh:mm"),
        _ => None,
    }
}

fn style_number_formats(styles: &str) -> Vec<Option<crate::layout::NumberFormat>> {
    let mut custom = std::collections::HashMap::new();
    let num_fmt_re = Regex::new(r#"(?s)<numFmt\b([^>]*?)(?:/>|>)"#).unwrap();
    for captures in num_fmt_re.captures_iter(styles) {
        let attrs = &captures[1];
        let Some(id) = attr(attrs, "numFmtId").and_then(|value| value.parse::<u32>().ok()) else {
            continue;
        };
        if let Some(code) = attr(attrs, "formatCode") {
            custom.insert(id, code);
        }
    }
    let block_re = Regex::new(r#"(?s)<cellXfs\b[^>]*>(.*?)</cellXfs>"#).unwrap();
    let Some(block) = block_re.captures(styles) else {
        return Vec::new();
    };
    let xf_re = Regex::new(r#"(?s)<xf\b([^>]*?)(?:/>|>)"#).unwrap();
    xf_re
        .captures_iter(&block[1])
        .map(|captures| {
            let id = attr(&captures[1], "numFmtId").and_then(|value| value.parse::<u32>().ok())?;
            let code = custom
                .get(&id)
                .cloned()
                .or_else(|| builtin_number_format(id).map(str::to_string))?;
            crate::layout::NumberFormat::parse(&code)
                .or_else(|_| crate::layout::NumberFormat::parse_raw(&code))
                .ok()
        })
        .collect()
}

fn column_formats_for(
    header: &[String],
    styles: &[usize],
    style_formats: &[Option<crate::layout::NumberFormat>],
) -> Vec<(String, Option<crate::layout::NumberFormat>)> {
    header
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let style = styles.get(index).copied().unwrap_or(0);
            (name.clone(), style_formats.get(style).cloned().flatten())
        })
        .collect()
}

fn has_any_format(columns: &[(String, Option<crate::layout::NumberFormat>)]) -> bool {
    columns.iter().any(|(_, format)| format.is_some())
}

/// Export a CSV file as a single-sheet workbook, streaming rows.
pub fn csv_to_xlsx(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
) -> std::io::Result<()> {
    csv_to_xlsx_with_rules(input, output, delimiter, tx, &[])
}

/// Export a CSV and add Excel conditional-formatting rules for some columns.
pub fn csv_to_xlsx_with_rules(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    rules: &[ConditionalRule],
) -> std::io::Result<()> {
    csv_to_xlsx_with_number_formats(input, output, delimiter, tx, rules, &[])
}

/// Export a CSV as one xlsx sheet with per-column Excel number formats.
pub fn csv_to_xlsx_with_number_formats(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    rules: &[ConditionalRule],
    formats: &[(String, crate::layout::NumberFormat)],
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        rules,
        formats,
        &[],
        &[],
        true,
        true,
        false,
        None,
        true,
        true,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

/// Export a CSV-as-xlsx sheet without the header auto-filter.
pub fn csv_to_xlsx_without_auto_filter(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    rules: &[ConditionalRule],
    formats: &[(String, crate::layout::NumberFormat)],
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        rules,
        formats,
        &[],
        &[],
        true,
        false,
        false,
        None,
        true,
        true,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

/// Export a CSV-as-xlsx sheet with explicit freeze and auto-filter choices.
#[allow(clippy::too_many_arguments)]
pub fn csv_to_xlsx_with_options(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    rules: &[ConditionalRule],
    formats: &[(String, crate::layout::NumberFormat)],
    freeze_header: bool,
    auto_filter: bool,
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        rules,
        formats,
        &[],
        &[],
        freeze_header,
        auto_filter,
        false,
        None,
        true,
        true,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

/// Export a CSV-as-xlsx sheet with all optional features at once.
#[allow(clippy::too_many_arguments)]
pub fn csv_to_xlsx_with_all(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    rules: &[ConditionalRule],
    formats: &[(String, crate::layout::NumberFormat)],
    validations: &[DataValidation],
    widths: &[(String, f64)],
    freeze_header: bool,
    auto_filter: bool,
    protect: bool,
    protect_password: Option<&str>,
    protect_objects: bool,
    protect_scenarios: bool,
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        rules,
        formats,
        validations,
        widths,
        freeze_header,
        auto_filter,
        protect,
        protect_password,
        protect_objects,
        protect_scenarios,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

/// Export a CSV as one xlsx sheet with explicit column widths.
pub fn csv_to_xlsx_with_column_widths(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    widths: &[(String, f64)],
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        &[],
        &[],
        &[],
        widths,
        true,
        true,
        false,
        None,
        true,
        true,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

/// Export a CSV as one xlsx sheet with worksheet protection enabled.
pub fn csv_to_xlsx_with_protection(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        &[],
        &[],
        &[],
        &[],
        true,
        true,
        true,
        None,
        true,
        true,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

/// Export a CSV as one xlsx sheet with dropdown data validation.
pub fn csv_to_xlsx_with_validations(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    validations: &[DataValidation],
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        &[],
        &[],
        validations,
        &[],
        true,
        true,
        false,
        None,
        true,
        true,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

/// Export a CSV-as-xlsx sheet without freezing the header row.
pub fn csv_to_xlsx_without_freeze(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    rules: &[ConditionalRule],
    formats: &[(String, crate::layout::NumberFormat)],
) -> std::io::Result<()> {
    let result = csv_to_xlsx_inner(
        input,
        output,
        delimiter,
        tx,
        rules,
        formats,
        &[],
        &[],
        false,
        true,
        false,
        None,
        true,
        true,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(output);
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn csv_to_xlsx_inner(
    input: &Path,
    output: &Path,
    delimiter: Delimiter,
    tx: &ProgressSender,
    rules: &[ConditionalRule],
    formats: &[(String, crate::layout::NumberFormat)],
    validations: &[DataValidation],
    widths: &[(String, f64)],
    freeze_header: bool,
    auto_filter: bool,
    protect: bool,
    protect_password: Option<&str>,
    protect_objects: bool,
    protect_scenarios: bool,
) -> std::io::Result<()> {
    let sheet_name = workbook_sheet_name(input);
    let total_bytes = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    tx.send(ProgressEvent::PhaseStart {
        phase: "Writing xlsx".into(),
        total_bytes,
    })
    .ok();

    let reader = open_decoded(input)?;
    let mut records = crate::csv_reader::RecordReader::new(
        BufReader::with_capacity(4 * 1024 * 1024, reader),
        4 * 1024 * 1024,
    );
    let mut record = Vec::new();
    if !records.next_record(&mut record)? {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx export needs a header row",
        ));
    }
    let headers = crate::csv_reader::parse_csv_record(
        String::from_utf8_lossy(&record).trim_end_matches(['\n', '\r']),
        delimiter.byte(),
    );
    if headers.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx export needs a non-empty header",
        ));
    }

    let file = std::fs::File::create(output)?;
    let mut zip = zip::ZipWriter::new(BufWriter::with_capacity(4 * 1024 * 1024, file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);

    write_part(&mut zip, "[Content_Types].xml", &content_types(), options)?;
    write_part(&mut zip, "_rels/.rels", root_rels(), options)?;
    write_part(
        &mut zip,
        "xl/workbook.xml",
        &workbook_xml(&sheet_name),
        options,
    )?;
    write_part(
        &mut zip,
        "xl/_rels/workbook.xml.rels",
        workbook_rels(),
        options,
    )?;
    let (styles, style_map) = styles_xml_with_rules_and_formats(rules, formats);
    write_part(&mut zip, "xl/styles.xml", &styles, options)?;

    zip.start_file("xl/worksheets/sheet1.xml", options)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    let mut sheet = String::new();
    sheet.push_str(XML_HEADER);
    sheet.push_str(
        "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
    );
    // No dimension hint: the streamed row count is unknown until the sheet is
    // complete, and a false A1 hint is worse than letting Excel calculate it.
    if freeze_header {
        sheet.push_str("<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>");
    }
    if !widths.is_empty() {
        let columns = sheet_columns_xml(&headers, &[], widths);
        sheet.push_str(&columns);
    }
    sheet.push_str("<sheetFormatPr defaultRowHeight=\"15\"/><sheetData>");
    write!(zip, "{}", sheet)?;

    // Header row.
    write!(zip, "<row r=\"1\">")?;
    for (index, header) in headers.iter().enumerate() {
        write_cell(&mut zip, index, 1, header, true)?;
    }
    write!(zip, "</row>")?;

    let mut data_rows: u64 = 0;
    loop {
        if !records.next_record(&mut record)? {
            break;
        }
        let cells = crate::csv_reader::parse_csv_record(
            String::from_utf8_lossy(&record).trim_end_matches(['\n', '\r']),
            delimiter.byte(),
        );
        if cells.iter().all(|cell| cell.is_empty()) {
            continue;
        }
        data_rows += 1;
        if data_rows > MAX_DATA_ROWS {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("xlsx supports at most {MAX_DATA_ROWS} data rows in one sheet"),
            ));
        }
        write!(zip, "<row r=\"{}\">", data_rows + 1)?;
        for (index, cell) in cells.iter().enumerate() {
            let format = formats
                .iter()
                .find(|(header, _)| header == &headers[index])
                .map(|(_, format)| format);
            match format {
                Some(format) => {
                    let code = format.name();
                    let style = style_map.get(&code).copied();
                    let mut xml = String::new();
                    write_formatted_cell(&mut xml, index, data_rows + 1, cell, format, style);
                    write!(zip, "{xml}")?;
                }
                None => write_cell(&mut zip, index, data_rows + 1, cell, false)?,
            }
        }
        write!(zip, "</row>")?;
        if data_rows.is_multiple_of(100_000) {
            tx.send(ProgressEvent::Info(format!("xlsx rows: {data_rows}")))
                .ok();
        }
    }
    write!(zip, "</sheetData>")?;
    if protect {
        match protect_password {
            Some(password) => write!(
                zip,
                "<sheetProtection sheet=\"1\" objects=\"{}\" scenarios=\"{}\" password=\"{}\" />",
                u8::from(protect_objects),
                u8::from(protect_scenarios),
                sheet_password_hash(password)
            )?,
            None => write!(
                zip,
                "<sheetProtection sheet=\"1\" objects=\"{}\" scenarios=\"{}\"/>",
                u8::from(protect_objects),
                u8::from(protect_scenarios)
            )?,
        }
    }
    if auto_filter && data_rows > 0 && !headers.is_empty() {
        let last_column = column_name(headers.len() - 1);
        write!(
            zip,
            "<autoFilter ref=\"A1:{last_column}{}\"/>",
            data_rows + 1
        )?;
    }
    if !rules.is_empty() && data_rows > 0 {
        let xml = conditional_formatting_xml(rules, &headers, data_rows + 1)?;
        write!(zip, "{}", xml)?;
    }
    if !validations.is_empty() && data_rows > 0 {
        let xml = data_validations_xml(validations, &headers, data_rows + 1)?;
        write!(zip, "{}", xml)?;
    }
    write!(zip, "</worksheet>")?;
    zip.finish()
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    tx.send(ProgressEvent::PhaseDone {
        phase: "Writing xlsx".into(),
    })
    .ok();
    tx.send(ProgressEvent::Finished {
        output: output.to_path_buf(),
    })
    .ok();
    Ok(())
}

/// Write multiple in-memory sheets (used by report/agent exports later).
pub fn write_sheets(output: &Path, sheets: &[Sheet]) -> std::io::Result<()> {
    write_sheets_with_formats(output, sheets, &[])
}

/// Write sheets with per-column formats and explicit freeze/auto-filter choices.
pub fn write_sheets_with_options_and_formats(
    output: &Path,
    sheets: &[Sheet],
    formats: &[Vec<crate::layout::NumberFormat>],
    freeze_header: bool,
    auto_filter: bool,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        formats,
        &[],
        freeze_header,
        auto_filter,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with explicit freeze and auto-filter choices.
pub fn write_sheets_with_options(
    output: &Path,
    sheets: &[Sheet],
    freeze_header: bool,
    auto_filter: bool,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        freeze_header,
        auto_filter,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets without a header auto-filter.
pub fn write_sheets_without_auto_filter(output: &Path, sheets: &[Sheet]) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        true,
        false,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets without freezing the header row on any sheet.
pub fn write_sheets_without_freeze(output: &Path, sheets: &[Sheet]) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        false,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets and map each column's display format into an Excel cell style.
///
/// Formats are per sheet and per column: `formats[sheet][column]`. A missing
/// entry means plain text/number. The mapping is intentionally the same
/// `NumberFormat` used by the viewer, so `#,##0.00`, `0.0%`, `$#,##0.00`
/// and date/time codes do not get invented twice.
/// Write sheets with worksheet protection and a password hash on every sheet.
pub fn write_sheets_with_protection_password(
    output: &Path,
    sheets: &[Sheet],
    password: &str,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        true,
        true,
        true,
        Some(password),
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with worksheet protection on every sheet.
pub fn write_sheets_with_protection(output: &Path, sheets: &[Sheet]) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        true,
        true,
        true,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with per-sheet formats, widths, freeze/filter and protection.
#[allow(clippy::too_many_arguments)]
pub fn write_sheets_with_formats_widths_and_protection(
    output: &Path,
    sheets: &[Sheet],
    formats: &[Vec<crate::layout::NumberFormat>],
    widths: &[Vec<(String, f64)>],
    freeze_header: bool,
    auto_filter: bool,
    protect: bool,
    protect_password: Option<&str>,
    protect_objects: bool,
    protect_scenarios: bool,
    rules: &[ConditionalRule],
    validations: &[DataValidation],
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        formats,
        widths,
        freeze_header,
        auto_filter,
        protect,
        protect_password,
        protect_objects,
        protect_scenarios,
        rules,
        validations,
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with per-sheet visibility states (`visible`/`hidden`/`veryHidden`).
pub fn write_sheets_with_visibility(
    output: &Path,
    sheets: &[Sheet],
    sheet_states: &[String],
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        true,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        sheet_states,
    )
}

/// Write sheets with document core properties (title/creator/dates).
pub fn write_sheets_with_properties(
    output: &Path,
    sheets: &[Sheet],
    properties: &CoreProperties,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        true,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        Some(properties),
        &[],
    )
}

/// Write sheets with merged-cell ranges (`A1:B1`) applied per sheet.
pub fn write_sheets_with_merges(
    output: &Path,
    sheets: &[Sheet],
    merges: &[Vec<String>],
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        true,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        merges,
        &[],
        None,
        &[],
    )
}

/// Write sheets with explicit row heights (`(row_number, height)`).
pub fn write_sheets_with_heights(
    output: &Path,
    sheets: &[Sheet],
    row_heights: &[Vec<(u64, f64)>],
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        &[],
        true,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        row_heights,
        None,
        &[],
    )
}

/// Write sheets with formats, widths and freeze/filter choices.
pub fn write_sheets_with_formats_widths_and_options(
    output: &Path,
    sheets: &[Sheet],
    formats: &[Vec<crate::layout::NumberFormat>],
    widths: &[Vec<(String, f64)>],
    freeze_header: bool,
    auto_filter: bool,
    protect: bool,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        formats,
        widths,
        freeze_header,
        auto_filter,
        protect,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with formats plus freeze/filter choices.
pub fn write_sheets_with_formats_and_options(
    output: &Path,
    sheets: &[Sheet],
    formats: &[Vec<crate::layout::NumberFormat>],
    freeze_header: bool,
    auto_filter: bool,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        formats,
        &[],
        freeze_header,
        auto_filter,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with per-sheet formats and widths together.
pub fn write_sheets_with_formats_and_widths(
    output: &Path,
    sheets: &[Sheet],
    formats: &[Vec<crate::layout::NumberFormat>],
    widths: &[Vec<(String, f64)>],
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        formats,
        widths,
        true,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with widths plus freeze/filter choices.
pub fn write_sheets_with_widths_and_options(
    output: &Path,
    sheets: &[Sheet],
    widths: &[Vec<(String, f64)>],
    freeze_header: bool,
    auto_filter: bool,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        widths,
        freeze_header,
        auto_filter,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with widths, freeze/filter choices and a protection password.
#[allow(clippy::too_many_arguments)]
pub fn write_sheets_with_options_and_password(
    output: &Path,
    sheets: &[Sheet],
    widths: &[Vec<(String, f64)>],
    freeze_header: bool,
    auto_filter: bool,
    password: Option<&str>,
    protect_objects: bool,
    protect_scenarios: bool,
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        widths,
        freeze_header,
        auto_filter,
        true,
        password,
        protect_objects,
        protect_scenarios,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

/// Write sheets with per-sheet column width overrides.
pub fn write_sheets_with_widths(
    output: &Path,
    sheets: &[Sheet],
    widths: &[Vec<(String, f64)>],
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        &[],
        widths,
        true,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

pub fn write_sheets_with_formats(
    output: &Path,
    sheets: &[Sheet],
    formats: &[Vec<crate::layout::NumberFormat>],
) -> std::io::Result<()> {
    write_sheets_inner(
        output,
        sheets,
        formats,
        &[],
        true,
        true,
        false,
        None,
        true,
        true,
        &[],
        &[],
        &[],
        &[],
        None,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
fn write_sheets_inner(
    output: &Path,
    sheets: &[Sheet],
    formats: &[Vec<crate::layout::NumberFormat>],
    widths: &[Vec<(String, f64)>],
    freeze_header: bool,
    auto_filter: bool,
    protect: bool,
    protect_password: Option<&str>,
    protect_objects: bool,
    protect_scenarios: bool,
    rules: &[ConditionalRule],
    validations: &[DataValidation],
    merges: &[Vec<String>],
    row_heights: &[Vec<(u64, f64)>],
    properties: Option<&CoreProperties>,
    sheet_states: &[String],
) -> std::io::Result<()> {
    if sheets.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx needs at least one sheet",
        ));
    }
    if !widths.is_empty() && widths.len() != sheets.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx widths need one entry per sheet",
        ));
    }
    if !formats.is_empty() && formats.len() != sheets.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx formats need one entry per sheet",
        ));
    }
    if !merges.is_empty() && merges.len() != sheets.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx merges need one entry per sheet",
        ));
    }
    if !row_heights.is_empty() && row_heights.len() != sheets.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx row heights need one entry per sheet",
        ));
    }
    if !sheet_states.is_empty() && sheet_states.len() != sheets.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx sheet states need one entry per sheet",
        ));
    }
    for state in sheet_states {
        if !matches!(state.as_str(), "visible" | "hidden" | "veryHidden") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "xlsx sheet state must be visible, hidden, or veryHidden",
            ));
        }
    }
    let flat_formats: Vec<crate::layout::NumberFormat> = formats
        .iter()
        .flat_map(|columns| columns.iter().cloned())
        .collect();
    let (styles, style_map) = if rules.is_empty() {
        styles_xml_for(&flat_formats)
    } else {
        let pairs: Vec<(String, crate::layout::NumberFormat)> = flat_formats
            .iter()
            .cloned()
            .map(|format| (String::new(), format))
            .collect();
        styles_xml_with_rules_and_formats(rules, &pairs)
    };
    let file = std::fs::File::create(output)?;
    let mut zip = zip::ZipWriter::new(BufWriter::with_capacity(4 * 1024 * 1024, file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    write_part(
        &mut zip,
        "[Content_Types].xml",
        &content_types_for_with_properties(sheets.len(), properties.is_some()),
        options,
    )?;
    write_part(
        &mut zip,
        "_rels/.rels",
        &root_rels_with_properties(properties.is_some()),
        options,
    )?;
    write_part(&mut zip, "xl/styles.xml", &styles, options)?;
    if let Some(properties) = properties {
        write_part(
            &mut zip,
            "docProps/core.xml",
            &core_properties_xml(properties),
            options,
        )?;
    }

    let mut workbook = String::from(XML_HEADER);
    workbook.push_str("<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><bookViews><workbookView/></bookViews><sheets>");
    let mut rels = String::from(XML_HEADER);
    rels.push_str(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    let mut used_names = std::collections::HashSet::new();
    for (index, sheet) in sheets.iter().enumerate() {
        let mut name = workbook_sheet_name(std::path::Path::new(&sheet.name));
        let base = name.clone();
        let mut suffix = 2;
        while !used_names.insert(name.clone()) {
            name = format!("{}_{}", base.chars().take(28).collect::<String>(), suffix);
            suffix += 1;
        }
        let id = index + 1;
        let state = sheet_states
            .get(index)
            .filter(|state| state.as_str() != "visible")
            .map(|state| format!(" state=\"{}\"", xml_attr(state)))
            .unwrap_or_default();
        workbook.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{id}\"{state} r:id=\"rId{}\"/>",
            xml_attr(&name),
            id + 1
        ));
        rels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{id}.xml\"/>",
            id + 1
        ));
    }
    workbook.push_str("</sheets><calcPr calcId=\"0\"/></workbook>");
    rels.push_str("<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>");
    write_part(&mut zip, "xl/workbook.xml", &workbook, options)?;
    write_part(&mut zip, "xl/_rels/workbook.xml.rels", &rels, options)?;

    for (index, sheet) in sheets.iter().enumerate() {
        let id = index + 1;
        zip.start_file(format!("xl/worksheets/sheet{id}.xml"), options)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let mut xml = String::from(XML_HEADER);
        xml.push_str(
            "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
        );
        if freeze_header {
            xml.push_str("<sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>");
        }
        let sheet_heights = row_heights.get(index);
        let height_attr = |row: u64| -> String {
            sheet_heights
                .and_then(|heights| heights.iter().find(|(number, _)| *number == row))
                .map(|(_, height)| format!(" ht=\"{height}\" customHeight=\"1\""))
                .unwrap_or_default()
        };
        let sheet_widths = widths.get(index).map(Vec::as_slice).unwrap_or(&[]);
        xml.push_str(&sheet_columns_xml(
            &sheet.headers,
            &sheet.rows,
            sheet_widths,
        ));
        xml.push_str("<sheetData>");
        xml.push_str(&format!("<row r=\"1\"{}>", height_attr(1)));
        for (column, header) in sheet.headers.iter().enumerate() {
            write_cell_string(&mut xml, column, 1, header, true);
        }
        xml.push_str("</row>");
        for (row, cells) in sheet.rows.iter().enumerate() {
            let number = row as u64 + 2;
            if number - 1 > MAX_DATA_ROWS {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("xlsx supports at most {MAX_DATA_ROWS} data rows in one sheet"),
                ));
            }
            xml.push_str(&format!("<row r=\"{number}\"{}>", height_attr(number)));
            let sheet_formats = formats.get(index).map(Vec::as_slice).unwrap_or(&[]);
            for (column, cell) in cells.iter().enumerate() {
                match sheet_formats.get(column) {
                    Some(format) => {
                        let code = format.name();
                        let style = style_map.get(&code).copied();
                        write_formatted_cell(&mut xml, column, number, cell, format, style);
                    }
                    None => write_cell_string(&mut xml, column, number, cell, false),
                }
            }
            xml.push_str("</row>");
        }
        xml.push_str("</sheetData>");
        if protect {
            match protect_password {
                Some(password) => xml.push_str(&format!(
                    "<sheetProtection sheet=\"1\" objects=\"{}\" scenarios=\"{}\" password=\"{}\" />",
                    u8::from(protect_objects),
                    u8::from(protect_scenarios),
                    sheet_password_hash(password)
                )),
                None => xml.push_str(&format!(
                    "<sheetProtection sheet=\"1\" objects=\"{}\" scenarios=\"{}\"/>",
                    u8::from(protect_objects),
                    u8::from(protect_scenarios)
                )),
            }
        }
        if let Some(ranges) = merges.get(index) {
            if !ranges.is_empty() {
                xml.push_str(&format!("<mergeCells count=\"{}\">", ranges.len()));
                for range in ranges {
                    xml.push_str(&format!(
                        "<mergeCell ref=\"{}\"/>",
                        xml_attribute(range.trim())
                    ));
                }
                xml.push_str("</mergeCells>");
            }
        }
        if !rules.is_empty() && !sheet.rows.is_empty() && !sheet.headers.is_empty() {
            let last_row = sheet.rows.len() as u64 + 1;
            xml.push_str(&conditional_formatting_xml(
                rules,
                &sheet.headers,
                last_row,
            )?);
        }
        if !validations.is_empty() && !sheet.rows.is_empty() && !sheet.headers.is_empty() {
            let last_row = sheet.rows.len() as u64 + 1;
            xml.push_str(&data_validations_xml(
                validations,
                &sheet.headers,
                last_row,
            )?);
        }
        if auto_filter && !sheet.rows.is_empty() && !sheet.headers.is_empty() {
            let last_column = column_name(sheet.headers.len() - 1);
            xml.push_str(&format!(
                "<autoFilter ref=\"A1:{last_column}{}\"/>",
                sheet.rows.len() + 1
            ));
        }
        xml.push_str("</worksheet>");
        write!(zip, "{xml}")?;
    }
    zip.finish()
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}

const XML_HEADER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";

fn write_part(
    zip: &mut zip::ZipWriter<BufWriter<std::fs::File>>,
    name: &str,
    body: &str,
    options: zip::write::SimpleFileOptions,
) -> std::io::Result<()> {
    zip.start_file(name, options)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    zip.write_all(body.as_bytes())
}

fn content_types() -> String {
    content_types_for(1)
}

fn content_types_for(sheets: usize) -> String {
    let mut xml = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
        "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
        "<Default Extension=\"xml\" ContentType=\"application/xml\"/>",
        "<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>",
        "<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>"
    ));
    for index in 1..=sheets {
        xml.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{index}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
    }
    xml.push_str("</Types>");
    xml
}
fn content_types_for_with_properties(sheets: usize, doc_props: bool) -> String {
    let mut xml = content_types_for(sheets);
    if doc_props {
        xml = xml.replace(
            "</Types>",
            "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>",
        );
    }
    xml
}

fn root_rels_with_properties(doc_props: bool) -> String {
    let mut xml = root_rels().to_string();
    if doc_props {
        xml = xml.replace(
            "</Relationships>",
            "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>",
        );
    }
    xml
}

fn core_properties_xml(properties: &CoreProperties) -> String {
    let mut xml = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">"
    ));
    if let Some(title) = properties.title.as_deref() {
        xml.push_str(&format!("<dc:title>{}</dc:title>", xml_text(title)));
    }
    if let Some(creator) = properties.creator.as_deref() {
        xml.push_str(&format!("<dc:creator>{}</dc:creator>", xml_text(creator)));
    }
    if let Some(created) = properties.created.as_deref() {
        xml.push_str(&format!(
            "<dcterms:created xsi:type=\"dcterms:W3CDTF\">{}</dcterms:created>",
            xml_text(created)
        ));
    }
    if let Some(modified) = properties.modified.as_deref() {
        xml.push_str(&format!(
            "<dcterms:modified xsi:type=\"dcterms:W3CDTF\">{}</dcterms:modified>",
            xml_text(modified)
        ));
    }
    xml.push_str("</cp:coreProperties>");
    xml
}

fn root_rels() -> &'static str {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>",
        "</Relationships>"
    )
}

fn workbook_rels() -> &'static str {
    concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>",
        "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>",
        "</Relationships>"
    )
}

fn workbook_xml(sheet_name: &str) -> String {
    format!(
        "{}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><bookViews><workbookView/></bookViews><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId2\"/></sheets><calcPr calcId=\"0\"/></workbook>",
        XML_HEADER,
        xml_attr(sheet_name)
    )
}

fn styles_xml_for(
    formats: &[crate::layout::NumberFormat],
) -> (String, std::collections::HashMap<String, usize>) {
    let mut codes: Vec<String> = Vec::new();
    for format in formats {
        let code = format.name();
        if code != "plain" && code != "yyyy-mm-dd" && !codes.contains(&code) {
            codes.push(code);
        }
    }
    let mut map = std::collections::HashMap::new();
    for (index, code) in codes.iter().enumerate() {
        map.insert(code.clone(), 3 + index);
    }
    let mut num_fmts = String::from(
        "<numFmts count=\"1\"><numFmt numFmtId=\"14\" formatCode=\"yyyy-mm-dd\"/></numFmts>",
    );
    if !codes.is_empty() {
        num_fmts = format!("<numFmts count=\"{}\">", codes.len() + 1);
        num_fmts.push_str("<numFmt numFmtId=\"14\" formatCode=\"yyyy-mm-dd\"/>");
        for (index, code) in codes.iter().enumerate() {
            num_fmts.push_str(&format!(
                "<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>",
                164 + index,
                xml_attr(code)
            ));
        }
        num_fmts.push_str("</numFmts>");
    }
    let mut cell_xfs = String::from(concat!(
        "<cellXfs count=\"3\">",
        "<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>",
        "<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/>",
        "<xf numFmtId=\"14\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>"
    ));
    for (index, _) in codes.iter().enumerate() {
        cell_xfs.push_str(&format!(
            "<xf numFmtId=\"{}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>",
            164 + index
        ));
    }
    cell_xfs.push_str("</cellXfs>");
    let styles = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
            "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
            "<fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/><family val=\"2\"/></font></fonts>",
            "<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>",
            "<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>",
            "<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>",
            "{}",
            "{}",
            "<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>",
            "</styleSheet>"
        ),
        num_fmts, cell_xfs
    );
    (styles, map)
}

fn write_formatted_cell(
    out: &mut String,
    column: usize,
    row: u64,
    value: &str,
    format: &crate::layout::NumberFormat,
    style: Option<usize>,
) {
    use crate::layout::NumberFormat;
    let reference = format!("{}{}", column_name(column), row);
    let trimmed = value.trim();
    match format {
        NumberFormat::Colored { inner, .. } => {
            write_formatted_cell(out, column, row, value, inner.as_ref(), style);
            return;
        }
        NumberFormat::Plain => {
            out.push_str(&cell_xml(column, row, value, false));
            return;
        }
        NumberFormat::Text => {
            if !value.is_empty() {
                out.push_str(&format!(
                    "<c r=\"{reference}\" s=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    style.unwrap_or(0),
                    xml_text(value)
                ));
            }
            return;
        }
        NumberFormat::DateTime { pattern } => {
            let serial = if pattern.eq_ignore_ascii_case("[h]:mm:ss") {
                trimmed
                    .parse::<f64>()
                    .ok()
                    .or_else(|| elapsed_serial(trimmed))
            } else {
                None
            }
            .or_else(|| datetime_serial(trimmed))
            .or_else(|| date_serial(trimmed).map(|serial| serial as f64))
            .or_else(|| time_serial(trimmed));
            if let Some(serial) = serial {
                out.push_str(&format!(
                    "<c r=\"{reference}\" s=\"{}\"><v>{serial}</v></c>",
                    style.unwrap_or(2)
                ));
                return;
            }
        }
        NumberFormat::Custom { .. }
        | NumberFormat::Decimal { .. }
        | NumberFormat::Percent { .. }
        | NumberFormat::Currency { .. }
        | NumberFormat::Scientific { .. }
        | NumberFormat::Accounting { .. }
        | NumberFormat::Fraction { .. } => {
            let numeric = !trimmed.is_empty()
                && !(trimmed.starts_with('0') && !trimmed.starts_with("0.") && trimmed != "0")
                && trimmed.parse::<f64>().is_ok();
            if numeric {
                out.push_str(&format!(
                    "<c r=\"{reference}\" s=\"{}\"><v>{}</v></c>",
                    style.unwrap_or(0),
                    xml_text(trimmed)
                ));
                return;
            }
        }
    }
    out.push_str(&cell_xml(column, row, value, false));
}

fn cell_xml(column: usize, row: u64, value: &str, header: bool) -> String {
    let style = if header { " s=\"1\"" } else { "" };
    let reference = format!("{}{}", column_name(column), row);
    if value.is_empty() && !header {
        return String::new();
    }
    let trimmed = value.trim();
    if !header && !value.is_empty() {
        if let Some(serial) = date_serial(trimmed) {
            return format!("<c r=\"{reference}\" s=\"2\"><v>{serial}</v></c>");
        }
    }
    let numeric =
        !header && !value.is_empty() && !value.starts_with('0') && trimmed.parse::<f64>().is_ok();
    if numeric {
        return format!(
            "<c r=\"{reference}\"{style}><v>{}</v></c>",
            xml_text(trimmed)
        );
    }
    if !header && (trimmed.eq_ignore_ascii_case("true") || trimmed.eq_ignore_ascii_case("false")) {
        return format!(
            "<c r=\"{reference}\"{style} t=\"b\"><v>{}</v></c>",
            if trimmed.eq_ignore_ascii_case("true") {
                "1"
            } else {
                "0"
            }
        );
    }
    format!(
        "<c r=\"{reference}\"{style} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
        xml_text(value)
    )
}

fn write_cell<W: Write>(
    out: &mut W,
    column: usize,
    row: u64,
    value: &str,
    header: bool,
) -> std::io::Result<()> {
    write!(out, "{}", cell_xml(column, row, value, header))
}

fn write_cell_string(out: &mut String, column: usize, row: u64, value: &str, header: bool) {
    out.push_str(&cell_xml(column, row, value, header));
}

fn dxf_color(name: &str) -> Option<(&'static str, &'static str)> {
    match name.to_ascii_lowercase().as_str() {
        "red" => Some(("FFFFC7CE", "FFFFC7CE")),
        "amber" | "yellow" => Some(("FFFFEB9C", "FFFFEB9C")),
        "green" => Some(("FFC6EFCE", "FFC6EFCE")),
        "blue" => Some(("FFBDD7EE", "FFBDD7EE")),
        _ => None,
    }
}

fn dxf_colors(rules: &[ConditionalRule]) -> Vec<(&'static str, &'static str)> {
    let mut colors = Vec::new();
    for rule in rules {
        let color = dxf_color(&rule.color).unwrap_or(("FFFFC7CE", "FFFFC7CE"));
        if !colors.contains(&color) {
            colors.push(color);
        }
    }
    colors
}

fn dxf_ids(rules: &[ConditionalRule]) -> Vec<usize> {
    let colors = dxf_colors(rules);
    rules
        .iter()
        .map(|rule| {
            let color = dxf_color(&rule.color).unwrap_or(("FFFFC7CE", "FFFFC7CE"));
            colors.iter().position(|item| *item == color).unwrap_or(0)
        })
        .collect()
}

fn styles_xml_with_rules_and_formats(
    rules: &[ConditionalRule],
    formats: &[(String, crate::layout::NumberFormat)],
) -> (String, std::collections::HashMap<String, usize>) {
    let flat: Vec<crate::layout::NumberFormat> =
        formats.iter().map(|(_, format)| format.clone()).collect();
    let (mut out, map) = styles_xml_for(&flat);
    if rules.is_empty() {
        return (out, map);
    }
    let colors = dxf_colors(rules);
    let mut dxfs = String::from("<dxfs count=\"");
    dxfs.push_str(&colors.len().to_string());
    dxfs.push_str("\">");
    for (fg, bg) in colors {
        dxfs.push_str(&format!(
            "<dxf><fill><patternFill patternType=\"solid\"><fgColor rgb=\"{fg}\"/><bgColor rgb=\"{bg}\"/></patternFill></fill></dxf>"
        ));
    }
    dxfs.push_str("</dxfs>");
    out = out.replace("</styleSheet>", &format!("{dxfs}</styleSheet>"));
    (out, map)
}

fn quote_formula(value: &str) -> String {
    if value.parse::<f64>().is_ok() {
        value.to_string()
    } else {
        formula_literal(value)
    }
}

/// A double-quoted Excel formula string. Inner quotes are doubled, and the
/// XML text is escaped so the formula parser receives the intended literal.
fn xml_attribute(value: &str) -> String {
    let mut escaped = String::new();
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn validation_bound_serial(bound: &str, kind: NumericKind) -> std::io::Result<String> {
    if bound.parse::<f64>().is_ok() {
        return Ok(bound.to_string());
    }
    let serial = match kind {
        NumericKind::Date => date_serial(bound).map(|serial| serial as f64),
        NumericKind::Time => time_serial(bound),
        NumericKind::Whole | NumericKind::Decimal => None,
    };
    serial.map(|value| format!("{value}")).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("data validation bound {bound:?} is not a date/time or serial"),
        )
    })
}

fn data_validations_xml(
    validations: &[DataValidation],
    headers: &[String],
    last_row: u64,
) -> std::io::Result<String> {
    let mut out = format!("<dataValidations count=\"{}\">", validations.len());
    for validation in validations {
        let index = headers
            .iter()
            .position(|header| header == &validation.column)
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("data validation column not found: {}", validation.column),
                )
            })?;
        if validation.formula.is_none()
            && validation.values.is_empty()
            && validation.numeric.is_none()
            && validation.list_range.is_none()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "data validation needs at least one value",
            ));
        }
        if validation.numeric.is_some()
            && (validation.formula.is_some() || !validation.values.is_empty())
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "numeric data validation cannot combine with a list or custom formula",
            ));
        }
        if let Some(range) = validation.list_range.as_deref() {
            let range = range.trim();
            if range.is_empty() || range.chars().count() > 255 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "data validation list range must be 1-255 characters",
                ));
            }
            if validation.formula.is_some()
                || validation.numeric.is_some()
                || !validation.values.is_empty()
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "data validation list range cannot combine with other sources",
                ));
            }
        }
        let mut error_style = String::new();
        if let Some(style) = validation.error_style.as_deref() {
            if !matches!(style, "stop" | "warning" | "information") {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "data validation error style must be stop, warning, or information",
                ));
            }
            error_style = format!(" errorStyle=\"{style}\"");
        }
        if validation.formula.is_some() && !validation.values.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "data validation cannot combine a list with a custom formula",
            ));
        }
        if validation.formula.is_none()
            && validation
                .values
                .iter()
                .any(|value| value.contains(',') || value.contains('"'))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "data validation values cannot contain commas or quotes",
            ));
        }
        let joined = validation.values.join(",");
        if validation.formula.is_none() && joined.chars().count() > 255 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "data validation list is longer than Excel's 255-character limit",
            ));
        }
        let column = column_name(index);
        let mut prompt = String::new();
        if validation.prompt_title.is_some() || validation.prompt_message.is_some() {
            let title = validation.prompt_title.as_deref().unwrap_or_default();
            let message = validation.prompt_message.as_deref().unwrap_or_default();
            if title.chars().count() > 32 || message.chars().count() > 255 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "data validation prompt title (32) or message (255) is too long",
                ));
            }
            prompt.push_str(&format!(
                " showInputMessage=\"1\" promptTitle=\"{}\" prompt=\"{}\"",
                xml_attribute(title),
                xml_attribute(message)
            ));
        }
        let mut error = String::new();
        if validation.error_title.is_some() || validation.error_message.is_some() {
            let title = validation.error_title.as_deref().unwrap_or_default();
            let message = validation.error_message.as_deref().unwrap_or_default();
            if title.chars().count() > 32 || message.chars().count() > 255 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "data validation error title (32) or message (255) is too long",
                ));
            }
            error.push_str(&format!(
                " errorTitle=\"{}\" error=\"{}\"",
                xml_attribute(title),
                xml_attribute(message)
            ));
        }
        if let Some(range) = validation.list_range.as_deref() {
            out.push_str(&format!(
                "<dataValidation type=\"list\" allowBlank=\"{}\" showErrorMessage=\"1\"{prompt}{error}{error_style} sqref=\"{column}2:{column}{last_row}\"><formula1>{}</formula1></dataValidation>",
                if validation.allow_blank { "1" } else { "0" },
                xml_text(range.trim())
            ));
        } else if let Some(numeric) = validation.numeric.as_ref() {
            let min = numeric
                .min
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty());
            let max = numeric
                .max
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty());
            if min.is_none() && max.is_none() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "numeric data validation needs a min or max bound",
                ));
            }
            for bound in [min, max].into_iter().flatten() {
                if bound.chars().count() > 255 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "data validation bound is longer than 255 characters",
                    ));
                }
            }
            let kind = match numeric.kind {
                NumericKind::Whole => "whole",
                NumericKind::Decimal => "decimal",
                NumericKind::Date => "date",
                NumericKind::Time => "time",
            };
            let (min, max) = if matches!(numeric.kind, NumericKind::Date | NumericKind::Time) {
                (
                    min.map(|value| validation_bound_serial(value, numeric.kind))
                        .transpose()?,
                    max.map(|value| validation_bound_serial(value, numeric.kind))
                        .transpose()?,
                )
            } else {
                (min.map(str::to_string), max.map(str::to_string))
            };
            let (operator, formula1, formula2) = match (min.as_deref(), max.as_deref()) {
                (Some(min), Some(max)) => ("between", min.to_string(), Some(max.to_string())),
                (Some(min), None) => ("greaterThanOrEqual", min.to_string(), None),
                (None, Some(max)) => ("lessThanOrEqual", max.to_string(), None),
                (None, None) => unreachable!(),
            };
            let second = formula2
                .map(|max| format!("<formula2>{}</formula2>", xml_text(&max)))
                .unwrap_or_default();
            out.push_str(&format!(
                "<dataValidation type=\"{kind}\" operator=\"{operator}\" allowBlank=\"{}\" showErrorMessage=\"1\"{prompt}{error}{error_style} sqref=\"{column}2:{column}{last_row}\"><formula1>{}</formula1>{second}</dataValidation>",
                if validation.allow_blank { "1" } else { "0" },
                xml_text(&formula1)
            ));
        } else if let Some(formula) = validation.formula.as_deref() {
            if formula.trim().is_empty() || formula.chars().count() > 255 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "data validation formula must be 1-255 characters",
                ));
            }
            out.push_str(&format!(
                "<dataValidation type=\"custom\" allowBlank=\"{}\" showErrorMessage=\"1\"{prompt}{error}{error_style} sqref=\"{column}2:{column}{last_row}\"><formula1>{}</formula1></dataValidation>",
                if validation.allow_blank { "1" } else { "0" },
                xml_text(formula)
            ));
        } else {
            out.push_str(&format!(
                "<dataValidation type=\"list\" allowBlank=\"{}\" showErrorMessage=\"1\"{prompt}{error}{error_style} sqref=\"{column}2:{column}{last_row}\"><formula1>{}</formula1></dataValidation>",
                if validation.allow_blank { "1" } else { "0" },
                formula_literal(&joined)
            ));
        }
    }
    out.push_str("</dataValidations>");
    Ok(out)
}

fn formula_literal(value: &str) -> String {
    let mut escaped = String::new();
    for ch in value.chars() {
        match ch {
            '"' => escaped.push_str("\"\""),
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            _ => escaped.push(ch),
        }
    }
    format!("\"{escaped}\"")
}

fn parse_hex_color(text: &str) -> Option<String> {
    let text = text.trim().trim_start_matches('#');
    if text.len() == 6 && text.chars().all(|ch| ch.is_ascii_hexdigit()) {
        Some(format!("FF{}", text.to_ascii_uppercase()))
    } else {
        None
    }
}

fn conditional_formatting_xml(
    rules: &[ConditionalRule],
    headers: &[String],
    last_row: u64,
) -> std::io::Result<String> {
    let mut out = String::new();
    let dxf_ids = dxf_ids(rules);
    for (index, rule) in rules.iter().enumerate() {
        let dxf = dxf_ids[index];
        let column = headers
            .iter()
            .position(|header| header == &rule.column)
            .ok_or_else(|| {
                invalid(&format!(
                    "highlight column {:?} is not a header",
                    rule.column
                ))
            })?;
        let (operator, formula) = match rule.operator.as_str() {
            ">" => ("greaterThan", Some(rule.value.clone())),
            "<" => ("lessThan", Some(rule.value.clone())),
            ">=" => ("greaterThanOrEqual", Some(rule.value.clone())),
            "<=" => ("lessThanOrEqual", Some(rule.value.clone())),
            "=" => ("equal", Some(rule.value.clone())),
            "!=" => ("notEqual", Some(rule.value.clone())),
            // Excel's Top 10 / Bottom 10 family: the rank is N, not a comparison.
            "between" | "notBetween" => {
                let parts: Vec<&str> = rule.value.split(',').map(str::trim).collect();
                if parts.len() != 2 {
                    return Err(invalid(&format!(
                        "highlight {} needs two comma-separated bounds",
                        rule.operator
                    )));
                }
                let operator = if rule.operator == "between" {
                    "between"
                } else {
                    "notBetween"
                };
                let first = quote_formula(parts[0]);
                let second = quote_formula(parts[1]);
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"cellIs\" dxfId=\"{dxf}\" priority=\"{priority}\" operator=\"{operator}\"><formula>{first}</formula><formula>{second}</formula></cfRule></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "blank" | "containsBlanks" | "nonblank" | "notContainsBlanks" => {
                let blank = rule.operator == "blank" || rule.operator == "containsBlanks";
                let (kind, formula) = if blank {
                    (
                        "containsBlanks",
                        format!("LEN(TRIM({col}2))=0", col = column_name(column)),
                    )
                } else {
                    (
                        "notContainsBlanks",
                        format!("LEN(TRIM({col}2))>0", col = column_name(column)),
                    )
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"{kind}\" dxfId=\"{dxf}\" priority=\"{priority}\"><formula>{formula}</formula></cfRule></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "beginsWith" | "startsWith" | "endsWith" => {
                if rule.value.trim().is_empty() {
                    return Err(invalid(&format!(
                        "highlight {} needs a non-empty text",
                        rule.operator
                    )));
                }
                let text = xml_attr(&rule.value);
                let literal = formula_literal(&rule.value);
                let (kind, formula) = if rule.operator == "endsWith" {
                    (
                        "endsWith",
                        format!(
                            "RIGHT({col}2,LEN({literal}))={literal}",
                            col = column_name(column)
                        ),
                    )
                } else {
                    (
                        "beginsWith",
                        format!(
                            "LEFT({col}2,LEN({literal}))={literal}",
                            col = column_name(column)
                        ),
                    )
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"{kind}\" dxfId=\"{dxf}\" priority=\"{priority}\" operator=\"{kind}\" text=\"{text}\"><formula>{formula}</formula></cfRule></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "dataBar" | "databar" => {
                let Some(value) = parse_hex_color(&rule.value) else {
                    return Err(invalid(&format!(
                        "highlight dataBar color {:?} is not #RRGGBB",
                        rule.value
                    )));
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"dataBar\" priority=\"{priority}\"><dataBar><cfvo type=\"min\"/><cfvo type=\"max\"/><color rgb=\"{value}\"/></dataBar></cfRule></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "today" | "yesterday" | "last7Days" | "last30Days" | "thisWeek" | "lastWeek"
            | "nextWeek" | "thisMonth" | "lastMonth" | "nextMonth" => {
                let col = column_name(column);
                let (period, formula) = match rule.operator.as_str() {
                    "today" => ("today", format!("FLOOR({col}2,1)=TODAY()")),
                    "yesterday" => ("yesterday", format!("FLOOR({col}2,1)=TODAY()-1")),
                    "last7Days" => (
                        "last7Days",
                        format!("AND(FLOOR({col}2,1)>TODAY()-7,FLOOR({col}2,1)<=TODAY())"),
                    ),
                    "last30Days" => (
                        "last30Days",
                        format!("AND(FLOOR({col}2,1)>TODAY()-30,FLOOR({col}2,1)<=TODAY())"),
                    ),
                    "thisWeek" => (
                        "thisWeek",
                        format!(
                            "AND(FLOOR({col}2,1)>=TODAY()-WEEKDAY(TODAY(),2)+1,FLOOR({col}2,1)<TODAY()-WEEKDAY(TODAY(),2)+8)"
                        ),
                    ),
                    "lastWeek" => (
                        "lastWeek",
                        format!(
                            "AND(FLOOR({col}2,1)>=TODAY()-WEEKDAY(TODAY(),2)-6,FLOOR({col}2,1)<TODAY()-WEEKDAY(TODAY(),2)+1)"
                        ),
                    ),
                    "nextMonth" | "lastMonth" | "thisMonth" => {
                        let start = match rule.operator.as_str() {
                            "thisMonth" => 0,
                            "lastMonth" => -1,
                            _ => 1,
                        };
                        (
                            rule.operator.as_str(),
                            format!(
                                "AND(FLOOR({col}2,1)>=DATE(YEAR(TODAY()),MONTH(TODAY()){start:+},1),FLOOR({col}2,1)<DATE(YEAR(TODAY()),MONTH(TODAY()){end:+},1))",
                                start = start,
                                end = start + 1,
                            ),
                        )
                    }
                    _ => (
                        "nextWeek",
                        format!(
                            "AND(FLOOR({col}2,1)>=TODAY()-WEEKDAY(TODAY(),2)+8,FLOOR({col}2,1)<TODAY()-WEEKDAY(TODAY(),2)+15)"
                        ),
                    ),
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"timePeriod\" dxfId=\"{dxf}\" priority=\"{priority}\" timePeriod=\"{period}\"><formula>{formula}</formula></cfRule></conditionalFormatting>",
                    priority = index + 1,
                ));
                continue;
            }
            "iconSet" | "iconset" => {
                let preset = if rule.value.trim().is_empty() {
                    "3TrafficLights1"
                } else {
                    match rule.value.trim() {
                        "3TrafficLights1" | "3Symbols" | "3Arrows" | "3Arrows2" | "3Flags"
                        | "3Stars" => rule.value.trim(),
                        other => {
                            return Err(invalid(&format!(
                                "highlight iconSet preset {other:?} is not supported"
                            )))
                        }
                    }
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"iconSet\" priority=\"{priority}\"><iconSet iconSet=\"{preset}\"><cfvo type=\"percent\" val=\"0\"/><cfvo type=\"percent\" val=\"33\"/><cfvo type=\"percent\" val=\"67\"/></iconSet></cfRule></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "duplicate" | "duplicateValues" | "unique" | "uniqueValues" => {
                let kind = if rule.operator == "duplicate" || rule.operator == "duplicateValues" {
                    "duplicateValues"
                } else {
                    "uniqueValues"
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"{kind}\" dxfId=\"{dxf}\" priority=\"{priority}\"/></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "aboveAverage" | "belowAverage" => {
                let col = column_name(column);
                let formula = if rule.operator == "aboveAverage" {
                    format!("{col}2>AVERAGE({col}:{col})")
                } else {
                    format!("{col}2<AVERAGE({col}:{col})")
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"{kind}\" dxfId=\"{dxf}\" priority=\"{priority}\"><formula>{formula}</formula></cfRule></conditionalFormatting>",
                    kind = rule.operator,
                    priority = index + 1,
                ));
                continue;
            }
            "notContains" | "notContainsText" => {
                if rule.value.trim().is_empty() {
                    return Err(invalid("highlight notContainsText needs a non-empty text"));
                }
                let text = xml_attr(&rule.value);
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"notContainsText\" dxfId=\"{dxf}\" priority=\"{priority}\" operator=\"notContainsText\" text=\"{text}\"><formula>ISERROR(SEARCH({literal},{col}2))</formula></cfRule></conditionalFormatting>",
                    literal = formula_literal(&rule.value),
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "contains" | "containsText" => {
                if rule.value.trim().is_empty() {
                    return Err(invalid("highlight containsText needs a non-empty text"));
                }
                let text = xml_attr(&rule.value);
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"containsText\" dxfId=\"{dxf}\" priority=\"{priority}\" operator=\"containsText\" text=\"{text}\"><formula>NOT(ISERROR(SEARCH({literal},{col}2)))</formula></cfRule></conditionalFormatting>",
                    literal = formula_literal(&rule.value),
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "scale2" | "scale3" => {
                let expected = if rule.operator == "scale2" { 2 } else { 3 };
                let colors: Vec<&str> = rule.value.split(',').map(str::trim).collect();
                if colors.len() != expected {
                    return Err(invalid(&format!(
                        "highlight {} needs {expected} comma-separated colors",
                        rule.operator
                    )));
                }
                let mut rgb = String::new();
                for color in &colors {
                    let Some(value) = parse_hex_color(color) else {
                        return Err(invalid(&format!(
                            "highlight color {color:?} is not #RRGGBB"
                        )));
                    };
                    rgb.push_str(&format!("<color rgb=\"{value}\"/>"));
                }
                let cfvo = if expected == 2 {
                    "<cfvo type=\"min\"/><cfvo type=\"max\"/>".to_string()
                } else {
                    "<cfvo type=\"min\"/><cfvo type=\"percentile\" val=\"50\"/><cfvo type=\"max\"/>"
                        .to_string()
                };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"colorScale\" priority=\"{priority}\"><colorScale>{cfvo}{rgb}</colorScale></cfRule></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            "top" | "bottom" => {
                let (raw, percent) = match rule.value.strip_suffix('%') {
                    Some(raw) => (raw.trim(), true),
                    None => (rule.value.as_str(), false),
                };
                let rank = raw.parse::<u32>().map_err(|_| {
                    invalid(&format!(
                        "highlight {} rank {:?} is not a positive integer",
                        rule.operator, rule.value
                    ))
                })?;
                if rank == 0 {
                    return Err(invalid("highlight rank must be greater than 0"));
                }
                if percent && rank > 100 {
                    return Err(invalid("highlight percent rank must be 1–100"));
                }
                let kind = if rule.operator == "top" {
                    "top10"
                } else {
                    "bottom10"
                };
                let percent = if percent { " percent=\"1\"" } else { "" };
                out.push_str(&format!(
                    "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"{kind}\" dxfId=\"{dxf}\" priority=\"{priority}\" rank=\"{rank}\"{percent}/></conditionalFormatting>",
                    col = column_name(column),
                    priority = index + 1,
                ));
                continue;
            }
            other => {
                return Err(invalid(&format!(
                    "unsupported highlight operator {other:?}"
                )))
            }
        };
        let formula = formula.map(|value| {
            if value.parse::<f64>().is_ok() {
                value
            } else {
                format!("\"{}\"", xml_attr(&value))
            }
        });
        out.push_str(&format!(
            "<conditionalFormatting sqref=\"{col}2:{col}{last_row}\"><cfRule type=\"cellIs\" dxfId=\"{dxf}\" priority=\"{priority}\" operator=\"{operator}\"><formula>{formula}</formula></cfRule></conditionalFormatting>",
            col = column_name(column),
            priority = index + 1,
            formula = formula.unwrap_or_default()
        ));
    }
    Ok(out)
}

/// Built-in Excel number formats that represent dates.
fn date_style_map(styles: &str) -> Vec<bool> {
    let mut date_ids: Vec<u32> = (14..=22).chain(45..=47).collect();
    let num_fmt_re = Regex::new(r#"(?s)<numFmt\b([^>]*?)(?:/>|>)"#).unwrap();
    for captures in num_fmt_re.captures_iter(styles) {
        let attrs = &captures[1];
        if let Some(id) = attr(attrs, "numFmtId").and_then(|value| value.parse::<u32>().ok()) {
            if attr(attrs, "formatCode").is_some_and(|code| is_date_format(&code)) {
                date_ids.push(id);
            }
        }
    }
    let block_re = Regex::new(r#"(?s)<cellXfs\b[^>]*>(.*?)</cellXfs>"#).unwrap();
    let Some(block) = block_re.captures(styles) else {
        return Vec::new();
    };
    let xf_re = Regex::new(r#"(?s)<xf\b([^>]*?)(?:/>|>)"#).unwrap();
    xf_re
        .captures_iter(&block[1])
        .map(|captures| {
            attr(&captures[1], "numFmtId")
                .and_then(|value| value.parse::<u32>().ok())
                .is_some_and(|id| date_ids.contains(&id))
        })
        .collect()
}

fn is_date_format(code: &str) -> bool {
    let lower = code.to_ascii_lowercase();
    if lower.contains("[h]") {
        return false;
    }
    lower.contains("yyyy")
        || lower.contains("yy")
        || lower.contains("mmm")
        || lower.contains("mm/dd")
        || lower.contains("dd/mm")
        || lower.contains("m/d")
        || lower.contains("d/m")
        || lower.contains("hh")
        || lower.contains("h:mm")
        || lower.contains("mm:ss")
}

#[cfg(test)]
fn serial_to_date(serial: f64) -> Option<String> {
    serial_to_date_with_system(serial, false)
}

fn serial_to_date_with_system(serial: f64, date1904: bool) -> Option<String> {
    if !serial.is_finite() || serial < 0.0 {
        return None;
    }
    let mut whole = serial.floor() as i64;
    let mut seconds = ((serial - whole as f64) * 86_400.0).round() as i64;
    if seconds >= 86_400 {
        whole += 1;
        seconds = 0;
    }
    if !date1904 && whole == 0 {
        return (seconds > 0).then(|| format_clock(seconds));
    }
    if !date1904 && whole == 60 {
        // Excel keeps Lotus 1-2-3's fake 1900-02-29 for serial 60.
        return Some(if seconds == 0 {
            "1900-02-29".to_string()
        } else {
            format!("1900-02-29T{}", format_clock(seconds))
        });
    }
    let epoch = if date1904 {
        days_from_civil(1904, 1, 1)
    } else {
        days_from_civil(1899, 12, 30)
    };
    let max_serial = if date1904 {
        2_958_465 - 1_462
    } else {
        2_958_465
    };
    if !(0..=max_serial).contains(&whole) {
        return None;
    }
    let days = whole + epoch;
    let (year, month, day) = civil_from_days(days);
    if !date1904 && year < 1900 {
        return None;
    }
    if seconds == 0 {
        Some(format!("{year:04}-{month:02}-{day:02}"))
    } else {
        Some(format!(
            "{year:04}-{month:02}-{day:02}T{}",
            format_clock(seconds)
        ))
    }
}

fn format_clock(seconds: i64) -> String {
    let hour = seconds / 3_600;
    let minute = (seconds % 3_600) / 60;
    let second = seconds % 60;
    format!("{hour:02}:{minute:02}:{second:02}")
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (year + i64::from(month <= 2), month, day)
}

/// ISO date-time (`YYYY-MM-DDTHH:MM:SS` or space-separated) as one serial.
fn datetime_serial(text: &str) -> Option<f64> {
    let (date, time) = text.split_once('T').or_else(|| text.split_once(' '))?;
    Some(date_serial(date)? as f64 + time_serial(time)?)
}

/// A time-only cell (`HH:MM[:SS]`) as an Excel serial fraction of a day.
fn time_serial(text: &str) -> Option<f64> {
    let mut pieces = text.trim().split(':');
    let hour: u32 = pieces.next()?.parse().ok()?;
    let minute: u32 = pieces.next()?.parse().ok()?;
    let second: u32 = pieces.next().unwrap_or("0").parse().ok()?;
    if pieces.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some((hour * 3_600 + minute * 60 + second) as f64 / 86_400.0)
}

/// Elapsed clock (`H:MM:SS`, hours may exceed 23) as an Excel serial fraction.
fn elapsed_serial(text: &str) -> Option<f64> {
    let mut pieces = text.trim().split(':');
    let hour: u32 = pieces.next()?.parse().ok()?;
    let minute: u32 = pieces.next()?.parse().ok()?;
    let second: u32 = pieces.next()?.parse().ok()?;
    if pieces.next().is_some() || minute > 59 || second > 59 {
        return None;
    }
    Some((hour as f64 * 3_600.0 + minute as f64 * 60.0 + second as f64) / 86_400.0)
}

/// Strict ISO calendar date (`YYYY-MM-DD`) to an Excel 1900-date serial.
fn date_serial(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = value.get(0..4)?.parse().ok()?;
    let month: i64 = value.get(5..7)?.parse().ok()?;
    let day: i64 = value.get(8..10)?.parse().ok()?;
    if year < 1900 || !(1..=12).contains(&month) || day < 1 {
        return None;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if day > days_in_month {
        return None;
    }
    // 1899-12-30 is serial 0; the formula works for dates after 1900-03-01.
    Some(days_from_civil(year, month, day) - days_from_civil(1899, 12, 30))
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let adjustment = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + adjustment + day - 1;
    era * 146_097 + doe - 719_468
}

/// Convert a zero-based column index to Excel letters, e.g. 1 -> "B".
pub fn excel_column_letter(index: usize) -> String {
    column_name(index)
}

fn column_name(mut index: usize) -> String {
    let mut out = String::new();
    index += 1;
    while index > 0 {
        let remainder = (index - 1) % 26;
        out.push((b'A' + remainder as u8) as char);
        index = (index - 1) / 26;
    }
    out.chars().rev().collect()
}

fn workbook_sheet_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Sheet1");
    let cleaned: String = stem
        .chars()
        .map(|c| match c {
            '[' | ']' | ':' | '*' | '?' | '/' | '\\' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let name = cleaned.trim_matches('\'').trim();
    let name = if name.is_empty() { "Sheet1" } else { name };
    name.chars().take(31).collect()
}

/// One row height read back from `<row ht>`.
#[derive(Clone, Debug, PartialEq)]
pub struct RowHeight {
    pub row: u64,
    pub height: f64,
    pub custom_height: bool,
}

/// Hide one or more worksheet rows (`<row hidden="1">`).
pub fn xlsx_set_hidden_rows(path: &Path, rows: &[u64]) -> std::io::Result<()> {
    if rows.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "hidden rows list is empty",
        ));
    }
    let mut requested: Vec<u64> = rows.to_vec();
    requested.sort_unstable();
    requested.dedup();
    for row in &requested {
        if *row == 0 || *row > 1_048_576 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "row number must be 1-1048576",
            ));
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let row_re = Regex::new(r"<row\b[^>]*?/?>").unwrap();
    let mut handled: Vec<u64> = Vec::new();
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in row_re.find_iter(&sheet_xml) {
        let tag = capture.as_str();
        let row = tag_attribute(tag, "r")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        output.push_str(&sheet_xml[last..capture.start()]);
        if requested.contains(&row) {
            let closing = if tag.ends_with("/>") { "/>" } else { ">" };
            let body = tag.strip_suffix(closing).unwrap_or(tag);
            output.push_str(&format!("{body} hidden=\"1\"{closing}"));
            handled.push(row);
        } else {
            output.push_str(tag);
        }
        last = capture.end();
    }
    let missing: Vec<u64> = requested
        .iter()
        .filter(|row| !handled.contains(row))
        .copied()
        .collect();
    output.push_str(&sheet_xml[last..]);
    if !missing.is_empty() {
        let insert_at = output
            .find("</sheetData>")
            .ok_or_else(|| invalid("sheet1 has no sheetData block"))?;
        let mut extra = String::new();
        for row in missing {
            extra.push_str(&format!("<row r=\"{row}\" hidden=\"1\"/>"));
        }
        output.insert_str(insert_at, &extra);
    }
    sheet_xml = output;
    let temp = path.with_extension("hiddenrows.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set explicit point heights for one or more rows (1-409).
pub fn xlsx_set_row_heights(path: &Path, heights: &[(u64, f64)]) -> std::io::Result<()> {
    if heights.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "row heights list is empty",
        ));
    }
    let mut requested: Vec<(u64, f64)> = heights.to_vec();
    requested.sort_by_key(|(row, _)| *row);
    for (row, height) in &requested {
        if *row == 0 || *row > 1_048_576 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "row number must be 1-1048576",
            ));
        }
        if !height.is_finite() || *height <= 0.0 || *height > 409.0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "row height must be between 0 and 409 points",
            ));
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let row_re = Regex::new(r"<row\b[^>]*?/?>").unwrap();
    let mut handled: Vec<u64> = Vec::new();
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in row_re.find_iter(&sheet_xml) {
        let tag = capture.as_str();
        let row = tag_attribute(tag, "r")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        let target = requested
            .iter()
            .find(|(number, _)| *number == row)
            .map(|(_, height)| *height);
        output.push_str(&sheet_xml[last..capture.start()]);
        if let Some(height) = target {
            let closing = if tag.ends_with("/>") { "/>" } else { ">" };
            let body = tag.strip_suffix(closing).unwrap_or(tag);
            let replacement = format!(
                "{} ht=\"{}\" customHeight=\"1\"{}",
                body,
                trim_float(height),
                closing
            );
            output.push_str(&replacement);
            handled.push(row);
        } else {
            output.push_str(tag);
        }
        last = capture.end();
    }
    let mut missing: Vec<(u64, f64)> = requested
        .iter()
        .filter(|(row, _)| !handled.contains(row))
        .copied()
        .collect();
    if !missing.is_empty() {
        output.push_str(&sheet_xml[last..]);
        let insert_at = output
            .find("</sheetData>")
            .ok_or_else(|| invalid("sheet1 has no sheetData block"))?;
        let mut extra = String::new();
        for (row, height) in missing.drain(..) {
            extra.push_str(&format!(
                "<row r=\"{row}\" ht=\"{}\" customHeight=\"1\"/>",
                trim_float(height)
            ));
        }
        output.insert_str(insert_at, &extra);
    } else {
        output.push_str(&sheet_xml[last..]);
    }
    sheet_xml = output;
    let temp = path.with_extension("rowheights.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn trim_float(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Read explicit row heights declared on `<row ht>`.
pub fn xlsx_row_heights(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<RowHeight>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_row_heights(&sheet_xml))
}

fn parse_row_heights(sheet_xml: &str) -> Vec<RowHeight> {
    let mut out = Vec::new();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<row ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else { break };
        let tag = &tail[..=open];
        let height = tag_attribute(tag, "ht").and_then(|value| value.parse::<f64>().ok());
        if let Some(height) = height {
            if let Some(row) = tag_attribute(tag, "r").and_then(|value| value.parse::<u64>().ok()) {
                out.push(RowHeight {
                    row,
                    height,
                    custom_height: tag_attribute(tag, "customHeight").as_deref() == Some("1"),
                });
            }
        }
        rest = &tail[open + 1..];
    }
    out
}

/// One column width read back from `<cols>`.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnWidth {
    pub column: String,
    pub width: f64,
    pub custom_width: bool,
}

/// Read column widths declared in a worksheet's `<cols>` block.
pub fn xlsx_column_widths(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<ColumnWidth>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_column_widths(&sheet_xml))
}

fn parse_column_widths(sheet_xml: &str) -> Vec<ColumnWidth> {
    let mut out = Vec::new();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<col ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else { break };
        let tag = &tail[..=open];
        let width = tag_attribute(tag, "width").and_then(|value| value.parse::<f64>().ok());
        let min = tag_attribute(tag, "min").and_then(|value| value.parse::<usize>().ok());
        let max = tag_attribute(tag, "max").and_then(|value| value.parse::<usize>().ok());
        if let (Some(width), Some(min), Some(max)) = (width, min, max) {
            let custom_width = tag_attribute(tag, "customWidth").as_deref() == Some("1");
            for index in min..=max.min(min + 1024) {
                out.push(ColumnWidth {
                    column: column_name(index.saturating_sub(1)),
                    width,
                    custom_width,
                });
            }
        }
        rest = &tail[open + 1..];
    }
    out
}

/// Hidden rows and columns read back from a worksheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiddenLayout {
    /// 1-based row numbers with `hidden="1"`.
    pub rows: Vec<u64>,
    /// Excel column letters of `<col hidden="1">` entries (expanded across min..max).
    pub columns: Vec<String>,
}

/// Read hidden rows and columns for one worksheet.
pub fn xlsx_hidden_layout(input: &Path, sheet: Option<&str>) -> std::io::Result<HiddenLayout> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_hidden_layout(&sheet_xml))
}

fn parse_hidden_layout(sheet_xml: &str) -> HiddenLayout {
    let mut layout = HiddenLayout::default();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<row ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else { break };
        let tag = &tail[..=open];
        if tag_attribute(tag, "hidden").as_deref() == Some("1") {
            if let Some(row) = tag_attribute(tag, "r").and_then(|value| value.parse::<u64>().ok()) {
                layout.rows.push(row);
            }
        }
        rest = &tail[open + 1..];
    }
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<col ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else { break };
        let tag = &tail[..=open];
        if tag_attribute(tag, "hidden").as_deref() == Some("1") {
            let min = tag_attribute(tag, "min").and_then(|value| value.parse::<usize>().ok());
            let max = tag_attribute(tag, "max").and_then(|value| value.parse::<usize>().ok());
            if let (Some(min), Some(max)) = (min, max) {
                for index in min..=max.min(min + 1024) {
                    layout.columns.push(column_name(index.saturating_sub(1)));
                }
            }
        }
        rest = &tail[open + 1..];
    }
    layout
}

fn validate_merge_range(range: &str) -> std::io::Result<()> {
    let re = Regex::new(r"^[A-Z]{1,3}[0-9]+:[A-Z]{1,3}[0-9]+$").unwrap();
    if re.is_match(range.trim()) {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("merge range {range:?} must look like A1:B2"),
        ))
    }
}

/// Mark named worksheets as `hidden` in an existing xlsx workbook.
pub fn xlsx_hide_sheets(path: &Path, names: &[String]) -> std::io::Result<()> {
    if names.is_empty() {
        return Ok(());
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("hide.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut found_sheet = false;
    let sheet_re = Regex::new(r"<sheet\b[^>]*>").unwrap();
    let state_re = Regex::new(r#"\s+state="[^"]*""#).unwrap();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name != "xl/workbook.xml" {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        let workbook = String::from_utf8_lossy(&buffer).to_string();
        let mut xml = String::with_capacity(workbook.len() + 64);
        let mut last = 0;
        for capture in sheet_re.find_iter(&workbook) {
            xml.push_str(&workbook[last..capture.start()]);
            let tag = capture.as_str();
            let sheet_name = tag_attribute(tag, "name").unwrap_or_default();
            let mut replacement = state_re.replace_all(tag, "").to_string();
            if names.iter().any(|name| xml_unescape(&sheet_name) == *name) {
                found_sheet = true;
                replacement = replacement.replacen("/>", " state=\"hidden\"/>", 1);
            }
            xml.push_str(&replacement);
            last = capture.end();
        }
        xml.push_str(&workbook[last..]);
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "none of the requested sheets exist in the workbook",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or replace `<mergeCells>` on the first worksheet of an existing xlsx.
pub fn xlsx_set_merge_cells(path: &Path, ranges: &[String]) -> std::io::Result<()> {
    for range in ranges {
        validate_merge_range(range)?;
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("merge.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut found_sheet = false;
    let merge_re = Regex::new(r"(?s)<mergeCells\b.*?</mergeCells>|<mergeCells\b[^>]*/>").unwrap();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name == "xl/worksheets/sheet1.xml" {
            found_sheet = true;
            let mut xml = String::from_utf8_lossy(&buffer).to_string();
            xml = merge_re.replace_all(&xml, "").to_string();
            if !ranges.is_empty() {
                let mut block = format!("<mergeCells count=\"{}\">", ranges.len());
                for range in ranges {
                    block.push_str(&format!(
                        "<mergeCell ref=\"{}\"/>",
                        xml_attribute(range.trim())
                    ));
                }
                block.push_str("</mergeCells>");
                xml = xml.replace("</sheetData>", &format!("</sheetData>{block}"));
            }
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, xml.as_bytes())?;
        } else {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
        }
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/worksheets/sheet1.xml",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read custom document properties from `docProps/custom.xml`.
pub fn xlsx_custom_properties(input: &Path) -> std::io::Result<Vec<(String, String)>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let xml = match read_entry(&mut archive, "docProps/custom.xml") {
        Ok(value) => value,
        Err(_) => return Ok(Vec::new()),
    };
    let property_re = Regex::new(r#"(?s)<property\b([^>]*)>(.*?)</property>"#).unwrap();
    let tag_re = Regex::new(r"<[^>]*>").unwrap();
    Ok(property_re
        .captures_iter(&xml)
        .filter_map(|capture| {
            let name = tag_attribute(&format!("<property{}>", &capture[1]), "name")?;
            let value = xml_unescape(tag_re.replace_all(&capture[2], "").trim());
            Some((name, value))
        })
        .collect())
}

/// Add or replace one custom document property.
pub fn xlsx_set_custom_property(path: &Path, name: &str, value: &str) -> std::io::Result<()> {
    let name = name.trim();
    let value = value.trim();
    if name.is_empty() || name.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "custom property name must be 1-255 characters",
        ));
    }
    if value.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "custom property value must be at most 255 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let existing = xlsx_custom_properties(path)?;
    let mut entries: Vec<(String, String)> = existing
        .into_iter()
        .filter(|(old, _)| !old.eq_ignore_ascii_case(name))
        .collect();
    entries.push((name.to_string(), value.to_string()));
    let mut properties = String::new();
    for (index, (key, text)) in entries.iter().enumerate() {
        properties.push_str(&format!(
            "<property fmtid=\"{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}\" pid=\"{}\" name=\"{}\"><vt:lpwstr>{}</vt:lpwstr></property>",
            index + 2,
            xml_attribute(key),
            xml_attribute(text)
        ));
    }
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-properties\" xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\">{properties}</Properties>"
    );
    let temp = path.with_extension("customprops.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut types = None;
    let mut rels = None;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        if name == "docProps/custom.xml" {
            continue;
        }
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        match name.as_str() {
            "[Content_Types].xml" => types = Some(buffer),
            "_rels/.rels" => rels = Some(buffer),
            _ => {
                writer
                    .start_file(&name, options)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                std::io::Write::write_all(&mut writer, &buffer)?;
            }
        }
    }
    let mut types = String::from_utf8_lossy(&types.unwrap_or_default()).to_string();
    if !types.contains("/docProps/custom.xml") {
        types = types.replace(
            "</Types>",
            "<Override PartName=\"/docProps/custom.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.custom-properties+xml\"/></Types>",
        );
    }
    let mut rels = String::from_utf8_lossy(&rels.unwrap_or_default()).to_string();
    if !rels.contains("docProps/custom.xml") {
        rels = rels.replace(
            "</Relationships>",
            "<Relationship Id=\"rIdCustomProps\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties\" Target=\"docProps/custom.xml\"/></Relationships>",
        );
    }
    for (part, body) in [("[Content_Types].xml", types), ("_rels/.rels", rels)] {
        writer
            .start_file(part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body.as_bytes())?;
    }
    writer
        .start_file("docProps/custom.xml", options)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or replace `docProps/core.xml` in an existing xlsx by rewriting its parts.
pub fn xlsx_set_core_properties(path: &Path, properties: &CoreProperties) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("properties.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut types = None;
    let mut rels = None;
    let mut has_core = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        if name == "docProps/core.xml" {
            has_core = true;
            continue;
        }
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        match name.as_str() {
            "[Content_Types].xml" => types = Some(buffer),
            "_rels/.rels" => rels = Some(buffer),
            _ => {
                writer
                    .start_file(&name, options)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                std::io::Write::write_all(&mut writer, &buffer)?;
            }
        }
    }
    let mut types = String::from_utf8_lossy(&types.unwrap_or_default()).to_string();
    if !types.contains("/docProps/core.xml") {
        types = types.replace(
            "</Types>",
            "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>",
        );
    }
    let mut rels = String::from_utf8_lossy(&rels.unwrap_or_default()).to_string();
    if !rels.contains("docProps/core.xml") {
        rels = rels.replace(
            "</Relationships>",
            "<Relationship Id=\"rIdProps\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>",
        );
    }
    for (name, body) in [("[Content_Types].xml", types), ("_rels/.rels", rels)] {
        writer
            .start_file(name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body.as_bytes())?;
    }
    writer
        .start_file("docProps/core.xml", options)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::io::Write::write_all(&mut writer, core_properties_xml(properties).as_bytes())?;
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let _ = has_core;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Document core properties read back from `docProps/core.xml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreProperties {
    pub title: Option<String>,
    pub creator: Option<String>,
    pub created: Option<String>,
    pub modified: Option<String>,
}

/// Read `docProps/core.xml` values; a missing part yields all `None`.
pub fn xlsx_core_properties(input: &Path) -> std::io::Result<CoreProperties> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let core = match read_entry(&mut archive, "docProps/core.xml") {
        Ok(core) => core,
        Err(_) => return Ok(CoreProperties::default()),
    };
    Ok(CoreProperties {
        title: inner_text(&core, "dc:title"),
        creator: inner_text(&core, "dc:creator"),
        created: inner_text(&core, "dcterms:created"),
        modified: inner_text(&core, "dcterms:modified"),
    })
}

/// One workbook sheet entry with its visibility state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetVisibilityEntry {
    pub name: String,
    /// `visible`, `hidden`, or `veryHidden`.
    pub state: String,
}

/// Insert a blank column before `column` (1-based), shifting later cells right.
pub fn xlsx_insert_column(path: &Path, column: u32) -> std::io::Result<()> {
    if column == 0 || column > 16_384 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "column must be 1-16384",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let cell_re = Regex::new(r#"<c\b[^>]*r="([A-Z]+)(\d+)""#).unwrap();
    let mut shifted = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in cell_re.find_iter(&sheet_xml) {
        let whole = capture.as_str();
        let letters_start = whole.rfind("r=\"").map(|pos| pos + 3).unwrap_or(0);
        let letters_end = whole[letters_start..]
            .find(|ch: char| !ch.is_ascii_alphabetic())
            .map(|offset| letters_start + offset)
            .unwrap_or(whole.len());
        let letters = &whole[letters_start..letters_end];
        let number = column_letters_to_number(letters);
        shifted.push_str(&sheet_xml[last..capture.start()]);
        if number >= column {
            let replaced = format!(
                "{}r=\"{}{}\"",
                &whole[..letters_start - 3],
                column_number_to_letters(number + 1),
                &whole[letters_end..whole.len() - 1]
            );
            shifted.push_str(&replaced);
        } else {
            shifted.push_str(whole);
        }
        last = capture.end();
    }
    shifted.push_str(&sheet_xml[last..]);
    sheet_xml = shifted;
    let merge_re = Regex::new(r#"<mergeCell ref="([A-Z]+[0-9]+):([A-Z]+[0-9]+)""#).unwrap();
    let mut merges = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in merge_re.captures_iter(&sheet_xml) {
        let matched = capture.get(0).unwrap();
        merges.push_str(&sheet_xml[last..matched.start()]);
        let shifted_start = shift_single_ref(&capture[1], column);
        let shifted_end = shift_single_ref(&capture[2], column);
        merges.push_str(&format!("<mergeCell ref=\"{shifted_start}:{shifted_end}\""));
        last = matched.end();
    }
    merges.push_str(&sheet_xml[last..]);
    let col_re = Regex::new(r#"<col\b[^>]*?/?>"#).unwrap();
    let mut cols = String::with_capacity(merges.len());
    let mut last = 0;
    for capture in col_re.find_iter(&merges) {
        let tag = capture.as_str();
        let closing = if tag.ends_with("/>") { "/>" } else { ">" };
        let body = tag.strip_suffix(closing).unwrap_or(tag);
        cols.push_str(&merges[last..capture.start()]);
        let mut updated = body.to_string();
        if let Some(min) = tag_attribute(body, "min").and_then(|v| v.parse::<u32>().ok()) {
            if min >= column {
                updated = replace_attribute(&updated, "min", &(min + 1).to_string());
            }
        }
        if let Some(max) = tag_attribute(body, "max").and_then(|v| v.parse::<u32>().ok()) {
            if max >= column {
                updated = replace_attribute(&updated, "max", &(max + 1).to_string());
            }
        }
        cols.push_str(&format!("{updated}{closing}"));
        last = capture.end();
    }
    cols.push_str(&merges[last..]);
    sheet_xml = cols;
    let temp = path.with_extension("insertcol.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn shift_single_ref(reference: &str, column: u32) -> String {
    let mut letters = String::new();
    let mut digits = String::new();
    for ch in reference.chars() {
        if ch.is_ascii_alphabetic() {
            letters.push(ch);
        } else {
            digits.push(ch);
        }
    }
    let number = column_letters_to_number(&letters);
    if number >= column {
        format!("{}{digits}", column_number_to_letters(number + 1))
    } else {
        reference.to_string()
    }
}

/// Append one empty worksheet to an existing workbook.
pub fn xlsx_add_empty_sheet(path: &Path, name: &str) -> std::io::Result<()> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 31 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet name must be 1-31 characters",
        ));
    }
    if name.chars().any(|ch| "[]:*?/\\".contains(ch)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet name contains invalid characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels")?;
    let sheets = workbook_sheets(&workbook);
    if sheets
        .iter()
        .any(|sheet| sheet.name.eq_ignore_ascii_case(name))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("sheet {name:?} already exists"),
        ));
    }
    let mut max_sheet_id = 0u32;
    for sheet in &sheets {
        if let Ok(value) = sheet_xml_attribute_sheet_id(&workbook, &sheet.rid)
            .unwrap_or_default()
            .parse::<u32>()
        {
            max_sheet_id = max_sheet_id.max(value);
        }
    }
    let sheet_id = max_sheet_id + 1;
    let mut next_number = sheets.len() + 1;
    while archive
        .by_name(&format!("xl/worksheets/sheet{next_number}.xml"))
        .is_ok()
    {
        next_number += 1;
    }
    let used_ids: Vec<String> = Regex::new(r#"Id="([^"]+)""#)
        .unwrap()
        .captures_iter(&rels)
        .map(|capture| capture[1].to_string())
        .collect();
    let mut rid_number = 1u32;
    while used_ids.contains(&format!("rId{rid_number}")) {
        rid_number += 1;
    }
    let rid = format!("rId{rid_number}");
    let part = format!("worksheets/sheet{next_number}.xml");
    let updated_workbook = workbook.replacen(
        "</sheets>",
        &format!(
            "<sheet name=\"{}\" sheetId=\"{sheet_id}\" r:id=\"{rid}\"/></sheets>",
            xml_attribute(name)
        ),
        1,
    );
    let updated_rels = rels.replacen(
        "</Relationships>",
        &format!(
            "<Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"{part}\"/></Relationships>"
        ),
        1,
    );
    let mut types = read_entry(&mut archive, "[Content_Types].xml").unwrap_or_default();
    let part_path = format!("/xl/{part}");
    if !types.contains(&part_path) {
        types = types.replacen(
            "</Types>",
            &format!(
                "<Override PartName=\"{part_path}\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>"
            ),
            1,
        );
    }
    let sheet_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData/></worksheet>";
    let temp = path.with_extension("addsheet.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let data: Vec<u8> = match entry_name.as_str() {
            "xl/workbook.xml" => updated_workbook.as_bytes().to_vec(),
            "xl/_rels/workbook.xml.rels" => updated_rels.as_bytes().to_vec(),
            "[Content_Types].xml" => types.as_bytes().to_vec(),
            _ => buffer,
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &data)?;
    }
    writer
        .start_file(format!("xl/{part}"), options)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::io::Write::write_all(&mut writer, sheet_xml.as_bytes())?;
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn sheet_xml_attribute_sheet_id(workbook: &str, rid: &str) -> Option<String> {
    let sheet_re = Regex::new(r#"<sheet([^>]*?)(?:/>|>)"#).unwrap();
    for captures in sheet_re.captures_iter(workbook) {
        let attrs = &captures[1];
        if attr(attrs, "r:id").as_deref() == Some(rid) {
            return attr(attrs, "sheetId");
        }
    }
    None
}

/// Read each sheet's `state` attribute from workbook.xml.
pub fn xlsx_sheet_visibility(input: &Path) -> std::io::Result<Vec<SheetVisibilityEntry>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let mut out = Vec::new();
    let mut rest = workbook.as_str();
    while let Some(start) = rest.find("<sheet ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else { break };
        let tag = &tail[..=open];
        if let Some(name) = tag_attribute(tag, "name") {
            out.push(SheetVisibilityEntry {
                name: xml_unescape(&name),
                state: tag_attribute(tag, "state").unwrap_or_else(|| "visible".to_string()),
            });
        }
        rest = &tail[open + 1..];
    }
    Ok(out)
}

/// Merged-cell ranges read back from a worksheet, e.g. `A1:B2`.
pub fn xlsx_merged_ranges(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<String>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_merge_cells(&sheet_xml))
}

fn parse_merge_cells(sheet_xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<mergeCell ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else { break };
        if let Some(range) = tag_attribute(&tail[..=open], "ref") {
            out.push(range);
        }
        rest = &tail[open + 1..];
    }
    out
}

/// First-row header cell values, paired with their Excel column letters.
pub fn xlsx_header_names(
    input: &Path,
    sheet: Option<&str>,
) -> std::io::Result<Vec<(String, String)>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let shared = read_entry(&mut archive, "xl/sharedStrings.xml").unwrap_or_default();
    Ok(parse_header_names(&sheet_xml, &shared))
}

fn inner_text(block: &str, name: &str) -> Option<String> {
    let start = block.find(&format!("<{name}"))?;
    let open = block[start..].find('>')? + start;
    if block[start..=open].ends_with("/>") {
        return None;
    }
    let end = block[open + 1..].find(&format!("</{name}>"))? + open + 1;
    Some(xml_unescape(&block[open + 1..end]))
}

fn parse_header_names(sheet_xml: &str, shared_xml: &str) -> Vec<(String, String)> {
    let shared: Vec<String> = shared_xml
        .match_indices("<si>")
        .filter_map(|(start, _)| {
            let tail = &shared_xml[start..];
            let end = tail.find("</si>")?;
            inner_text(&tail[..end], "t")
        })
        .collect();
    let mut out = Vec::new();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<c ") {
        let tail = &rest[start..];
        let Some(end) = tail.find("</c>") else { break };
        let block = &tail[..end + "</c>".len()];
        let cell = tag_attribute(block, "r").unwrap_or_default();
        let row = cell
            .chars()
            .filter(|ch| ch.is_ascii_digit())
            .collect::<String>();
        if row != "1" {
            rest = &tail[end + "</c>".len()..];
            continue;
        }
        let letter: String = cell
            .chars()
            .take_while(|ch| ch.is_ascii_alphabetic())
            .collect();
        let name = if tag_attribute(block, "t").as_deref() == Some("s") {
            inner_text(block, "v")
                .and_then(|index| index.parse::<usize>().ok())
                .and_then(|index| shared.get(index).cloned())
                .unwrap_or_default()
        } else {
            inner_text(block, "t")
                .or_else(|| inner_text(block, "v"))
                .unwrap_or_default()
        };
        if !letter.is_empty() {
            out.push((letter, name));
        }
        rest = &tail[end + "</c>".len()..];
    }
    out
}

/// Frozen panes and auto-filter settings read back from a worksheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetViewInfo {
    pub frozen_rows: u64,
    pub frozen_columns: u64,
    pub auto_filter: Option<String>,
}

/// Read frozen panes and auto-filter settings for one worksheet.
pub fn xlsx_sheet_view(input: &Path, sheet: Option<&str>) -> std::io::Result<SheetViewInfo> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_sheet_view(&sheet_xml))
}

fn parse_sheet_view(sheet_xml: &str) -> SheetViewInfo {
    let pane = sheet_xml.find("<pane ").map(|start| {
        let tail = &sheet_xml[start..];
        let end = tail.find('>').map(|index| index + 1).unwrap_or(tail.len());
        &tail[..end]
    });
    let frozen_rows = pane
        .and_then(|tag| tag_attribute(tag, "ySplit"))
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let frozen_columns = pane
        .and_then(|tag| tag_attribute(tag, "xSplit"))
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let auto_filter = sheet_xml.find("<autoFilter ").and_then(|start| {
        let tail = &sheet_xml[start..];
        let end = tail.find('>')?;
        tag_attribute(&tail[..=end], "ref")
    });
    SheetViewInfo {
        frozen_rows,
        frozen_columns,
        auto_filter,
    }
}

/// One conditional-formatting rule read back from an xlsx sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionalFormatInfo {
    /// The sqref range the rule applies to, e.g. `B2:B100`.
    pub range: String,
    /// Excel cfRule type such as `cellIs`, `top10`, `aboveAverage`.
    pub rule_type: String,
    pub operator: Option<String>,
    pub value: Option<String>,
    /// ARGB fill colour taken from the matching dxf, when present.
    pub color: Option<String>,
}

/// Read conditional-formatting rules for one worksheet.
pub fn xlsx_conditional_formats(
    input: &Path,
    sheet: Option<&str>,
) -> std::io::Result<Vec<ConditionalFormatInfo>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let styles = read_entry(&mut archive, "xl/styles.xml").unwrap_or_default();
    Ok(parse_conditional_formats(&sheet_xml, &styles))
}

fn parse_conditional_formats(sheet_xml: &str, styles_xml: &str) -> Vec<ConditionalFormatInfo> {
    let dxf_colors = dxf_colors_from_styles(styles_xml);
    let mut out = Vec::new();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<conditionalFormatting ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else { break };
        let tag = &tail[..=open];
        let range = tag_attribute(tag, "sqref").unwrap_or_default();
        let body_end = tail[open + 1..]
            .find("</conditionalFormatting>")
            .map(|end| open + 1 + end)
            .unwrap_or(tail.len());
        let body = &tail[open + 1..body_end];
        let mut rules_rest = body;
        while let Some(rule_start) = rules_rest.find("<cfRule ") {
            let rule_tail = &rules_rest[rule_start..];
            let Some(rule_open) = rule_tail.find('>') else {
                break;
            };
            let rule_tag = &rule_tail[..=rule_open];
            let rule_body_end = rule_tail[rule_open + 1..]
                .find("</cfRule>")
                .map(|end| rule_open + 1 + end)
                .unwrap_or(rule_tail.len());
            let rule_body = &rule_tail[rule_open + 1..rule_body_end];
            let dxf_id =
                tag_attribute(rule_tag, "dxfId").and_then(|value| value.parse::<usize>().ok());
            out.push(ConditionalFormatInfo {
                range: range.clone(),
                rule_type: tag_attribute(rule_tag, "type").unwrap_or_else(|| "cellIs".into()),
                operator: tag_attribute(rule_tag, "operator"),
                value: element_text(rule_body, "formula"),
                color: dxf_id.and_then(|id| dxf_colors.get(id).cloned()),
            });
            rules_rest = &rule_tail[rule_body_end..];
        }
        rest = &tail[body_end..];
    }
    out
}

fn dxf_colors_from_styles(styles_xml: &str) -> Vec<String> {
    let mut colors = Vec::new();
    let mut rest = styles_xml;
    while let Some(start) = rest.find("<dxf>") {
        let tail = &rest[start..];
        let Some(end) = tail.find("</dxf>") else {
            break;
        };
        let block = &tail[..end + "</dxf>".len()];
        let rgb = ["fgColor", "bgColor"].iter().find_map(|name| {
            let needle = format!("{name} rgb=\"");
            let start = block.find(&needle)? + needle.len();
            let rest = &block[start..];
            let end = rest.find('"')?;
            Some(rest[..end].to_string())
        });
        if let Some(rgb) = rgb {
            colors.push(rgb);
        }
        rest = &tail[end + "</dxf>".len()..];
    }
    colors
}

/// One cell holding an Excel formula, with its cached value when present.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaCell {
    pub cell: String,
    pub formula: String,
    pub cached_value: Option<String>,
}

/// Read formulas (not just cached values) from one worksheet.
pub fn xlsx_formulas(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<FormulaCell>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_formula_cells(&sheet_xml))
}

fn parse_formula_cells(sheet_xml: &str) -> Vec<FormulaCell> {
    let mut out = Vec::new();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<c ") {
        let tail = &rest[start..];
        let Some(end) = tail.find("</c>") else {
            break;
        };
        let block = &tail[..end + "</c>".len()];
        let cell = tag_attribute(block, "r").unwrap_or_default();
        if let Some(formula) = formula_text(block) {
            out.push(FormulaCell {
                cell,
                formula,
                cached_value: element_text(block, "v"),
            });
        }
        rest = &tail[end + "</c>".len()..];
    }
    out
}

fn formula_text(block: &str) -> Option<String> {
    let start = block.find("<f")?;
    let open = block[start..].find('>')? + start;
    if block[start..=open].ends_with("/>") {
        return None;
    }
    let end = block[open + 1..].find("</f>")? + open + 1;
    Some(xml_unescape(&block[open + 1..end]))
}

/// Add or replace `<pageSetup>` on the first worksheet of an existing xlsx.
pub fn xlsx_set_page_setup(path: &Path, setup: &PageSetupInfo) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("setup.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut found_sheet = false;
    let setup_re = Regex::new(r"(?s)<pageSetup\b.*?</pageSetup>|<pageSetup\b[^>]*/>").unwrap();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name != "xl/worksheets/sheet1.xml" {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        found_sheet = true;
        let mut xml = String::from_utf8_lossy(&buffer).to_string();
        xml = setup_re.replace_all(&xml, "").to_string();
        let mut tag = String::from("<pageSetup");
        if let Some(orientation) = setup.orientation.as_deref() {
            tag.push_str(&format!(" orientation=\"{}\"", xml_attribute(orientation)));
        }
        if let Some(paper_size) = setup.paper_size {
            tag.push_str(&format!(" paperSize=\"{paper_size}\""));
        }
        if let Some(fit_to_width) = setup.fit_to_width {
            tag.push_str(&format!(" fitToWidth=\"{fit_to_width}\""));
        }
        if let Some(fit_to_height) = setup.fit_to_height {
            tag.push_str(&format!(" fitToHeight=\"{fit_to_height}\""));
        }
        if let Some(scale) = setup.scale {
            tag.push_str(&format!(" scale=\"{scale}\""));
        }
        tag.push_str("/>");
        xml = xml.replace("</worksheet>", &format!("{tag}</worksheet>"));
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/worksheets/sheet1.xml",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or replace `<headerFooter>` texts on the first worksheet of an existing xlsx.
pub fn xlsx_set_header_footer(path: &Path, info: &HeaderFooterInfo) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("headerfooter.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut found_sheet = false;
    let header_footer_re =
        Regex::new(r"(?s)<headerFooter\b.*?</headerFooter>|<headerFooter\b[^>]*/>").unwrap();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name != "xl/worksheets/sheet1.xml" {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        found_sheet = true;
        let mut xml = String::from_utf8_lossy(&buffer).to_string();
        xml = header_footer_re.replace_all(&xml, "").to_string();
        let mut block = String::from("<headerFooter");
        if info.even_header.is_some() || info.even_footer.is_some() {
            block.push_str(" differentOddEven=\"1\"");
        }
        if info.first_header.is_some() || info.first_footer.is_some() {
            block.push_str(" differentFirst=\"1\"");
        }
        block.push('>');
        for (tag, value) in [
            ("oddHeader", info.odd_header.as_deref()),
            ("oddFooter", info.odd_footer.as_deref()),
            ("evenHeader", info.even_header.as_deref()),
            ("evenFooter", info.even_footer.as_deref()),
            ("firstHeader", info.first_header.as_deref()),
            ("firstFooter", info.first_footer.as_deref()),
        ] {
            if let Some(value) = value {
                block.push_str(&format!("<{tag}>{}</{tag}>", xml_text(value)));
            }
        }
        block.push_str("</headerFooter>");
        xml = xml.replace("</worksheet>", &format!("{block}</worksheet>"));
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/worksheets/sheet1.xml",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or replace `<pageMargins>` on the first worksheet of an existing xlsx.
pub fn xlsx_set_page_margins(path: &Path, margins: &PageMargins) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("margins.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut found_sheet = false;
    let margins_re =
        Regex::new(r"(?s)<pageMargins\b.*?</pageMargins>|<pageMargins\b[^>]*/>").unwrap();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name != "xl/worksheets/sheet1.xml" {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        found_sheet = true;
        let mut xml = String::from_utf8_lossy(&buffer).to_string();
        xml = margins_re.replace_all(&xml, "").to_string();
        let tag = format!(
            "<pageMargins left=\"{}\" right=\"{}\" top=\"{}\" bottom=\"{}\" header=\"{}\" footer=\"{}\"/>",
            margins.left, margins.right, margins.top, margins.bottom, margins.header, margins.footer
        );
        if xml.contains("</sheetData>") {
            xml = xml.replace("</sheetData>", &format!("</sheetData>{tag}"));
        } else {
            xml = xml.replace("</worksheet>", &format!("{tag}</worksheet>"));
        }
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/worksheets/sheet1.xml",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or replace the `_xlnm.Print_Area` defined name in an existing xlsx.
pub fn xlsx_set_print_area(path: &Path, area: &str) -> std::io::Result<()> {
    let area = area.trim();
    if area.is_empty() || area.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "print area must be 1-255 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("printarea.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut found = false;
    let defined_re =
        Regex::new(r#"(?s)<definedName\b[^>]*name="_xlnm\.Print_Area"[^>]*>.*?</definedName>"#)
            .unwrap();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name != "xl/workbook.xml" {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        found = true;
        let mut xml = String::from_utf8_lossy(&buffer).to_string();
        let sheet = xml
            .find("<sheet ")
            .and_then(|start| {
                let tag_end = xml[start..].find('>')? + start;
                tag_attribute(&xml[start..=tag_end], "name")
            })
            .map(|name| xml_unescape(&name))
            .unwrap_or_else(|| "Sheet1".to_string());
        let value = if area.contains('!') {
            area.to_string()
        } else {
            format!("{sheet}!{area}")
        };
        let entry_xml = format!(
            "<definedName name=\"_xlnm.Print_Area\" localSheetId=\"0\">{}</definedName>",
            xml_text(&value)
        );
        if let Some(capture) = defined_re.find(&xml) {
            xml.replace_range(capture.range(), &entry_xml);
        } else if xml.contains("<definedNames>") {
            xml = xml.replace("<definedNames>", &format!("<definedNames>{entry_xml}"));
        } else if xml.contains("<definedNames") {
            let start = xml.find("<definedNames").unwrap();
            let end = xml[start..].find('>').unwrap() + start + 1;
            xml.insert_str(end, &entry_xml);
        } else {
            xml = xml.replace(
                "</workbook>",
                &format!("<definedNames>{entry_xml}</definedNames></workbook>"),
            );
        }
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/workbook.xml",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Page margins read back from `<pageMargins>`.
#[derive(Clone, Debug, PartialEq)]
pub struct PageMargins {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub header: f64,
    pub footer: f64,
}

/// Set outline level/hidden/collapsed on existing rows of the first worksheet.
pub fn xlsx_set_row_outlines(path: &Path, groups: &[OutlineGroup]) -> std::io::Result<()> {
    for group in groups {
        if group.index.parse::<u32>().is_err() || !(1..=7).contains(&group.level) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "outline row index must be numeric and level must be 1-7",
            ));
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("outline.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut found_sheet = false;
    let row_re = Regex::new(r"<row\b[^>]*>").unwrap();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name != "xl/worksheets/sheet1.xml" {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        found_sheet = true;
        let mut xml = String::from_utf8_lossy(&buffer).to_string();
        let mut applied = 0;
        let mut last = 0;
        let mut output = String::with_capacity(xml.len() + 64);
        for capture in row_re.find_iter(&xml) {
            output.push_str(&xml[last..capture.start()]);
            let tag = capture.as_str();
            let row_index = tag_attribute(tag, "r").unwrap_or_default();
            if let Some(group) = groups.iter().find(|group| group.index == row_index) {
                applied += 1;
                let mut replacement = tag.to_string();
                for attribute in ["outlineLevel", "hidden", "collapsed"] {
                    let pattern = format!(r#"\s+{attribute}="[^"]*""#);
                    let re = Regex::new(&pattern).unwrap();
                    replacement = re.replace_all(&replacement, "").to_string();
                }
                replacement = replacement.replacen(
                    ">",
                    &format!(
                        " outlineLevel=\"{}\"{} {}>",
                        group.level,
                        if group.hidden { " hidden=\"1\"" } else { "" },
                        if group.collapsed {
                            " collapsed=\"1\""
                        } else {
                            ""
                        }
                    ),
                    1,
                );
                output.push_str(&replacement);
            } else {
                output.push_str(tag);
            }
            last = capture.end();
        }
        output.push_str(&xml[last..]);
        xml = output;
        if applied != groups.len() {
            let _ = std::fs::remove_file(&temp);
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "outline groups reference rows that do not exist",
            ));
        }
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/worksheets/sheet1.xml",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// One row or column group level read from an xlsx worksheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineGroup {
    pub index: String,
    pub level: u8,
    pub hidden: bool,
    pub collapsed: bool,
}

/// Set the `<sheetPr><tabColor>` of named worksheets in an existing xlsx.
pub fn xlsx_set_sheet_tab_colors(path: &Path, colors: &[SheetTabColor]) -> std::io::Result<()> {
    if colors.is_empty() {
        return Ok(());
    }
    for entry in colors {
        if let Some(color) = entry.color.as_deref() {
            let valid = (color.len() == 6 || color.len() == 8)
                && color.chars().all(|ch| ch.is_ascii_hexdigit());
            if !valid {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("tab color {color:?} must be 6 or 8 hex digits"),
                ));
            }
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    let mut targets: Vec<(String, String)> = Vec::new();
    for sheet in &sheets {
        if !colors.iter().any(|entry| entry.sheet == sheet.name) {
            continue;
        }
        let Some(target) = relationship_target(&rels, &sheet.rid) else {
            continue;
        };
        let normalized = if let Some(stripped) = target.strip_prefix('/') {
            stripped.to_string()
        } else if target.starts_with("xl/") {
            target
        } else {
            format!("xl/{}", target.trim_start_matches("./"))
        };
        targets.push((sheet.name.clone(), normalized));
    }
    if targets.is_empty() && !sheets.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "none of the requested sheets exist in the workbook",
        ));
    }
    let mut pending = targets;
    let tab_re = Regex::new(r"(?s)<tabColor\b.*?</tabColor>|<tabColor\b[^>]*/>").unwrap();
    let temp = path.with_extension("tabs.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if !pending.iter().any(|(_, target)| *target == name) {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        let sheet_name = pending
            .iter()
            .find(|(_, target)| *target == name)
            .map(|(sheet, _)| sheet.clone())
            .unwrap_or_default();
        pending.retain(|(_, target)| *target != name);
        let entry_color = colors
            .iter()
            .find(|entry| entry.sheet == sheet_name)
            .and_then(|entry| entry.color.clone());
        let mut xml = String::from_utf8_lossy(&buffer).to_string();
        xml = tab_re.replace_all(&xml, "").to_string();
        if let Some(color) = entry_color {
            let tag = format!("<tabColor rgb=\"{}\"/>", xml_attribute(&color));
            if xml.contains("<sheetPr") {
                xml = xml.replace("</sheetPr>", &format!("{tag}</sheetPr>"));
            } else {
                let open = xml
                    .find("<worksheet")
                    .and_then(|start| xml[start..].find('>').map(|offset| start + offset + 1))
                    .ok_or_else(|| {
                        std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "worksheet root element missing",
                        )
                    })?;
                xml.insert_str(open, &format!("<sheetPr>{tag}</sheetPr>"));
            }
        }
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !pending.is_empty() {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "worksheet parts for requested sheets are missing",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add cell comments to the first worksheet of an existing xlsx.
///
/// Writes `xl/comments1.xml`, a minimal VML drawing, the sheet relationships and
/// the `legacyDrawing` reference so Excel shows the notes.
pub fn xlsx_set_comments(path: &Path, comments: &[CellComment]) -> std::io::Result<()> {
    if comments.is_empty() {
        return Ok(());
    }
    for comment in comments {
        if comment.cell.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "comment cell reference must not be empty",
            ));
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|entry| entry.name().to_string())
        })
        .collect();
    let temp = path.with_extension("comments.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut authors: Vec<String> = Vec::new();
    let mut author_ids: Vec<usize> = Vec::new();
    for comment in comments {
        let author = comment.author.clone().unwrap_or_default();
        let id = if let Some(existing) = authors.iter().position(|name| *name == author) {
            existing
        } else {
            authors.push(author);
            authors.len() - 1
        };
        author_ids.push(id);
    }
    let mut comments_xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<comments xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><authors>",
    );
    for author in &authors {
        comments_xml.push_str(&format!("<author>{}</author>", xml_text(author)));
    }
    comments_xml.push_str("</authors><commentList>");
    for (comment, author_id) in comments.iter().zip(author_ids.iter()) {
        comments_xml.push_str(&format!(
            "<comment ref=\"{}\" authorId=\"{}\"><text><r><t>{}</t></r></text></comment>",
            xml_attribute(&comment.cell),
            author_id,
            xml_text(&comment.text)
        ));
    }
    comments_xml.push_str("</commentList></comments>");
    let mut vml = String::from(
        "<xml xmlns:v=\"urn:schemas-microsoft-com:vml\" xmlns:o=\"urn:schemas-microsoft-com:office:office\" xmlns:x=\"urn:schemas-microsoft-com:office:excel\">",
    );
    for (index, comment) in comments.iter().enumerate() {
        vml.push_str(&format!(
            "<v:shape id=\"_x0000_s{}\" type=\"#_x0000_t202\" style=\"position:absolute;visibility:hidden\"><v:txBody><x:txBody><div>{}</div></x:txBody></v:txBody></v:shape>",
            1025 + index,
            xml_text(&comment.text)
        ));
    }
    vml.push_str("</xml>");
    let mut found_sheet = false;
    for name in &names {
        if name == "xl/comments1.xml" || name == "xl/drawings/vmlDrawing1.vml" {
            continue;
        }
        let mut entry = archive
            .by_name(name)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        drop(entry);
        let mut body = buffer;
        let mut inject = false;
        if name == "xl/worksheets/sheet1.xml" {
            found_sheet = true;
            let mut xml = String::from_utf8_lossy(&body).to_string();
            if !xml.contains("legacyDrawing") {
                xml = xml.replace(
                    "</worksheet>",
                    "<legacyDrawing r:id=\"rIdVmlComments\"/></worksheet>",
                );
            }
            body = xml.into_bytes();
        } else if name == "xl/worksheets/_rels/sheet1.xml.rels" {
            let mut xml = String::from_utf8_lossy(&body).to_string();
            let addition = "<Relationship Id=\"rIdComments\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments\" Target=\"../comments1.xml\"/><Relationship Id=\"rIdVmlComments\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing\" Target=\"../drawings/vmlDrawing1.vml\"/>";
            xml = xml.replace("</Relationships>", &format!("{addition}</Relationships>"));
            body = xml.into_bytes();
            inject = true;
        } else if name == "[Content_Types].xml" {
            let mut xml = String::from_utf8_lossy(&body).to_string();
            if !xml.contains("comments+xml") {
                xml = xml.replace(
                    "</Types>",
                    "<Override PartName=\"/xl/comments1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml\"/></Types>",
                );
            }
            if !xml.contains("Extension=\"vml\"") {
                xml = xml.replace(
                    "</Types>",
                    "<Default Extension=\"vml\" ContentType=\"application/vnd.openxmlformats-officedocument.vmlDrawing\"/></Types>",
                );
            }
            body = xml.into_bytes();
            inject = true;
        }
        let _ = inject;
        writer
            .start_file(name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &body)?;
    }
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/worksheets/sheet1.xml",
        ));
    }
    if !names
        .iter()
        .any(|name| name == "xl/worksheets/_rels/sheet1.xml.rels")
    {
        let rels_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdComments\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments\" Target=\"../comments1.xml\"/><Relationship Id=\"rIdVmlComments\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing\" Target=\"../drawings/vmlDrawing1.vml\"/></Relationships>";
        writer
            .start_file("xl/worksheets/_rels/sheet1.xml.rels", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, rels_xml.as_bytes())?;
    }
    for (name, body) in [
        ("xl/comments1.xml", comments_xml),
        ("xl/drawings/vmlDrawing1.vml", vml),
    ] {
        writer
            .start_file(name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or replace cell hyperlinks on the first worksheet of an existing xlsx.
pub fn xlsx_set_hyperlinks(path: &Path, links: &[CellHyperlink]) -> std::io::Result<()> {
    if links.is_empty() {
        return Ok(());
    }
    for link in links {
        if link.cell.is_empty() || link.target.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "hyperlink cell and target must not be empty",
            ));
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|entry| entry.name().to_string())
        })
        .collect();
    let mut sheet_xml = String::new();
    let mut rels_xml = String::new();
    let has_rels = names
        .iter()
        .any(|name| name == "xl/worksheets/_rels/sheet1.xml.rels");
    if has_rels {
        let mut entry = archive
            .by_name("xl/worksheets/_rels/sheet1.xml.rels")
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Read::read_to_string(&mut entry, &mut rels_xml)?;
    } else {
        rels_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".to_string();
    }
    {
        let mut entry = archive
            .by_name("xl/worksheets/sheet1.xml")
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Read::read_to_string(&mut entry, &mut sheet_xml)?;
    }
    let hyperlinks_re =
        Regex::new(r"(?s)<hyperlinks\b.*?</hyperlinks>|<hyperlinks\b[^>]*/>").unwrap();
    sheet_xml = hyperlinks_re.replace_all(&sheet_xml, "").to_string();
    let mut block = String::from("<hyperlinks>");
    let mut additions = String::new();
    for (index, link) in links.iter().enumerate() {
        if link.internal {
            block.push_str(&format!(
                "<hyperlink ref=\"{}\" location=\"{}\"{} />",
                xml_attribute(&link.cell),
                xml_attribute(&link.target),
                link.display
                    .as_deref()
                    .map(|display| format!(" display=\"{}\"", xml_attribute(display)))
                    .unwrap_or_default()
            ));
        } else {
            let rel_id = format!("rIdHyperlink{index}");
            block.push_str(&format!(
                "<hyperlink ref=\"{}\" r:id=\"{}\"{} />",
                xml_attribute(&link.cell),
                rel_id,
                link.display
                    .as_deref()
                    .map(|display| format!(" display=\"{}\"", xml_attribute(display)))
                    .unwrap_or_default()
            ));
            additions.push_str(&format!(
                "<Relationship Id=\"{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>",
                rel_id,
                xml_attribute(&link.target)
            ));
        }
    }
    block.push_str("</hyperlinks>");
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replace("</worksheet>", &format!("{block}</worksheet>"));
    if !additions.is_empty() {
        rels_xml = rels_xml.replace("</Relationships>", &format!("{additions}</Relationships>"));
    }
    let temp = path.with_extension("links.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let body = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes()
        } else if name == "xl/worksheets/_rels/sheet1.xml.rels" {
            rels_xml.as_bytes()
        } else {
            &buffer[..]
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body)?;
    }
    if !names
        .iter()
        .any(|name| name == "xl/worksheets/_rels/sheet1.xml.rels")
    {
        writer
            .start_file("xl/worksheets/_rels/sheet1.xml.rels", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, rels_xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or replace one workbook defined name in an existing xlsx.
pub fn xlsx_set_defined_name(
    path: &Path,
    name: &str,
    value: &str,
    scope: Option<&str>,
) -> std::io::Result<()> {
    let name = name.trim();
    let value = value.trim();
    if name.is_empty() || name.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "defined name must be 1-255 characters",
        ));
    }
    if value.is_empty() || value.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "defined name value must be 1-255 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheets = workbook_sheets(&workbook);
    let local_id = scope.map(|sheet| {
        sheets
            .iter()
            .position(|entry| entry.name == sheet)
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("sheet {sheet:?} does not exist in the workbook"),
                )
            })
    });
    let local_id = match local_id {
        Some(Ok(id)) => Some(id),
        Some(Err(error)) => return Err(error),
        None => None,
    };
    let mut xml = workbook.clone();
    let tag_re = Regex::new(r"<definedName\b[^>]*>.*?</definedName>").unwrap();
    let mut matches = Vec::new();
    for capture in tag_re.find_iter(&xml) {
        let block = capture.as_str();
        let open = block.find('>').unwrap_or(block.len());
        let tag = &block[..=open.min(block.len() - 1)];
        let existing_name = tag_attribute(tag, "name").unwrap_or_default();
        let existing_local =
            tag_attribute(tag, "localSheetId").and_then(|id| id.parse::<usize>().ok());
        if existing_name == name && existing_local == local_id {
            matches.push(capture.range());
        }
    }
    let entry = match local_id {
        Some(id) => format!(
            "<definedName name=\"{}\" localSheetId=\"{}\">{}</definedName>",
            xml_attribute(name),
            id,
            xml_text(value)
        ),
        None => format!(
            "<definedName name=\"{}\">{}</definedName>",
            xml_attribute(name),
            xml_text(value)
        ),
    };
    if let Some(range) = matches.first() {
        xml.replace_range(range.clone(), &entry);
    } else if xml.contains("<definedNames>") {
        xml = xml.replace("<definedNames>", &format!("<definedNames>{entry}"));
    } else if xml.contains("<definedNames") {
        let start = xml.find("<definedNames").unwrap();
        let end = xml[start..]
            .find('>')
            .map(|offset| start + offset + 1)
            .unwrap();
        xml.insert_str(end, &entry);
    } else {
        xml = xml.replace(
            "</workbook>",
            &format!("<definedNames>{entry}</definedNames></workbook>"),
        );
    }
    let temp = path.with_extension("names.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut part = archive.by_index(index)?;
        let part_name = part.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut part, &mut buffer)?;
        let body = if part_name == "xl/workbook.xml" {
            xml.as_bytes()
        } else {
            &buffer[..]
        };
        writer
            .start_file(&part_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Hide existing rows and whole columns in the first worksheet of an existing xlsx.
pub fn xlsx_set_hidden_lines(path: &Path, rows: &[u32], columns: &[String]) -> std::io::Result<()> {
    let column_numbers: Vec<u32> = columns
        .iter()
        .map(|letters| column_letters_to_number(letters.trim().to_ascii_uppercase().as_str()))
        .collect();
    if column_numbers.contains(&0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "hidden columns must be column letters like A, B",
        ));
    }
    if rows.is_empty() && columns.is_empty() {
        return Ok(());
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("hidden.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let row_re = Regex::new(r"<row\b[^>]*>").unwrap();
    let hidden_re = Regex::new(r#"\s+hidden="[^"]*""#).unwrap();
    let col_re = Regex::new(r"<col\b[^>]*>").unwrap();
    let mut found_sheet = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        if name != "xl/worksheets/sheet1.xml" {
            writer
                .start_file(&name, options)
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            std::io::Write::write_all(&mut writer, &buffer)?;
            continue;
        }
        found_sheet = true;
        let mut xml = String::from_utf8_lossy(&buffer).to_string();
        let mut applied = 0;
        let mut last = 0;
        let mut output = String::with_capacity(xml.len() + 64);
        for capture in row_re.find_iter(&xml) {
            output.push_str(&xml[last..capture.start()]);
            let tag = capture.as_str();
            let row = tag_attribute(tag, "r").and_then(|value| value.parse::<u32>().ok());
            if let Some(_row) = row.filter(|row| rows.contains(row)) {
                applied += 1;
                let mut replacement = hidden_re.replace_all(tag, "").to_string();
                replacement = replacement.replacen(">", " hidden=\"1\">", 1);
                output.push_str(&replacement);
            } else {
                output.push_str(tag);
            }
            last = capture.end();
        }
        output.push_str(&xml[last..]);
        xml = output;
        if applied != rows.len() {
            let _ = std::fs::remove_file(&temp);
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "hidden rows reference rows that do not exist",
            ));
        }
        if !column_numbers.is_empty() {
            let mut covered = vec![false; column_numbers.len()];
            let cols_start = xml.find("<cols>");
            if let Some(cols_start) = cols_start {
                let cols_end = xml[cols_start..]
                    .find("</cols>")
                    .map(|offset| cols_start + offset)
                    .ok_or_else(|| {
                        std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "worksheet <cols> block is not closed",
                        )
                    })?;
                let block = &xml[cols_start + "<cols>".len()..cols_end];
                let mut inner = String::new();
                let mut last = 0;
                for capture in col_re.find_iter(block) {
                    inner.push_str(&block[last..capture.start()]);
                    let tag = capture.as_str();
                    let min = tag_attribute(tag, "min").and_then(|v| v.parse::<u32>().ok());
                    let max_v = tag_attribute(tag, "max").and_then(|v| v.parse::<u32>().ok());
                    let mut replacement = tag.to_string();
                    let mut touched = false;
                    if let (Some(min), Some(max_v)) = (min, max_v) {
                        for (position, number) in column_numbers.iter().enumerate() {
                            if number >= &min && number <= &max_v {
                                covered[position] = true;
                                touched = true;
                            }
                        }
                    }
                    if touched {
                        replacement = hidden_re.replace_all(&replacement, "").to_string();
                        replacement = replacement.replacen(">", " hidden=\"1\">", 1);
                    }
                    inner.push_str(&replacement);
                    last = capture.end();
                }
                inner.push_str(&block[last..]);
                for (position, number) in column_numbers.iter().enumerate() {
                    if !covered[position] {
                        inner.push_str(&format!(
                            "<col min=\"{number}\" max=\"{number}\" hidden=\"1\"/>"
                        ));
                    }
                }
                let rebuilt = format!("<cols>{inner}</cols>");
                xml.replace_range(cols_start..cols_end + "</cols>".len(), &rebuilt);
            } else {
                let mut additions = String::new();
                for number in &column_numbers {
                    additions.push_str(&format!(
                        "<col min=\"{number}\" max=\"{number}\" hidden=\"1\"/>"
                    ));
                }
                if xml.contains("<sheetData") {
                    xml = xml.replace("<sheetData", &format!("<cols>{additions}</cols><sheetData"));
                } else {
                    xml = xml.replace(
                        "</worksheet>",
                        &format!("<cols>{additions}</cols></worksheet>"),
                    );
                }
            }
        }
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    if !found_sheet {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/worksheets/sheet1.xml",
        ));
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// One chart to add to a freshly exported single-sheet workbook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartSpec {
    /// Chart title shown above the plot area.
    pub title: String,
    /// Chart family: `bar` or `line`.
    pub kind: String,
    /// Categories range such as `one!$A$2:$A$5`.
    pub categories: String,
    /// Value ranges, one per series, such as `one!$B$2:$B$5`.
    pub series: Vec<String>,
}

/// Add one bar or line chart to the first worksheet of an existing xlsx.
///
/// Intended for single-file exports: it refuses workbooks that already embed a drawing.
pub fn xlsx_add_chart(path: &Path, spec: &ChartSpec) -> std::io::Result<()> {
    if spec.title.trim().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart title must not be empty",
        ));
    }
    if spec.kind != "bar" && spec.kind != "line" {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart kind must be bar or line",
        ));
    }
    if spec.series.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart needs at least one series",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|entry| entry.name().to_string())
        })
        .collect();
    if names.iter().any(|name| name.starts_with("xl/drawings/")) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook already contains drawings; adding charts on top is not supported",
        ));
    }
    let has_sheet_rels = names
        .iter()
        .any(|name| name == "xl/worksheets/_rels/sheet1.xml.rels");
    let mut sheet_rels = if has_sheet_rels {
        let mut entry = archive
            .by_name("xl/worksheets/_rels/sheet1.xml.rels")
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut entry, &mut xml)?;
        xml
    } else {
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".to_string()
    };
    let mut sheet_xml = {
        let mut entry = archive
            .by_name("xl/worksheets/sheet1.xml")
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut entry, &mut xml)?;
        xml
    };
    let mut content_types = {
        let mut entry = archive
            .by_name("[Content_Types].xml")
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut entry, &mut xml)?;
        xml
    };
    let mut chart_xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><c:chart>",
    );
    chart_xml.push_str(&format!(
        "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>{}</a:t></a:r></a:p></c:rich></c:tx></c:title>",
        xml_text(&spec.title)
    ));
    chart_xml.push_str("<c:plotArea><c:layout/>");
    chart_xml.push_str(&format!("<c:{}Chart>", spec.kind));
    if spec.kind == "bar" {
        chart_xml.push_str("<c:barDir val=\"col\"/><c:grouping val=\"clustered\"/>");
    }
    for (index, series) in spec.series.iter().enumerate() {
        chart_xml.push_str(&format!(
            "<c:ser><c:idx val=\"{index}\"/><c:order val=\"{index}\"/><c:tx><c:strRef><c:f>{}</c:f></c:strRef></c:tx><c:cat><c:strRef><c:f>{}</c:f></c:strRef></c:cat><c:val><c:numRef><c:f>{}</c:f></c:numRef></c:val></c:ser>",
            xml_text(series),
            xml_text(&spec.categories),
            xml_text(series)
        ));
    }
    chart_xml.push_str(&format!("</c:{}Chart>", spec.kind));
    chart_xml.push_str("<c:catAx><c:axId val=\"1\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"b\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"2\"/><c:crosses val=\"autoZero\"/><c:auto val=\"1\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/></c:catAx>");
    chart_xml.push_str("<c:valAx><c:axId val=\"2\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"l\"/><c:majorGridlines/><c:numFmt formatCode=\"General\" sourceLinked=\"1\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"1\"/><c:crosses val=\"autoZero\"/><c:crossBetween val=\"between\"/></c:valAx></c:plotArea>");
    chart_xml.push_str("<c:plotVisOnly val=\"1\"/></c:chart></c:chartSpace>");
    let drawing_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><xdr:twoCellAnchor><xdr:from><xdr:col>3</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>11</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>14</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to><xdr:graphicFrame><xdr:nvGraphicFramePr><xdr:cNvPr id=\"2\" name=\"Chart 1\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart r:id=\"rIdChart\"/></a:graphicData></a:graphic></xdr:graphicFrame><xdr:clientData/></xdr:twoCellAnchor></xdr:wsDr>".to_string();
    let drawing_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdChart\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart\" Target=\"../charts/chart1.xml\"/></Relationships>".to_string();
    sheet_rels = sheet_rels.replace(
        "</Relationships>",
        "<Relationship Id=\"rIdDrawing\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing\" Target=\"../drawings/drawing1.xml\"/></Relationships>",
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replace("</worksheet>", "<drawing r:id=\"rIdDrawing\"/></worksheet>");
    let overrides = "<Override PartName=\"/xl/drawings/drawing1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/><Override PartName=\"/xl/charts/chart1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>";
    content_types = content_types.replace("</Types>", &format!("{overrides}</Types>"));
    let temp = path.with_extension("chart.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut part = archive.by_index(index)?;
        let part_name = part.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut part, &mut buffer)?;
        let body = if part_name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes()
        } else if part_name == "xl/worksheets/_rels/sheet1.xml.rels" {
            sheet_rels.as_bytes()
        } else if part_name == "[Content_Types].xml" {
            content_types.as_bytes()
        } else {
            &buffer[..]
        };
        writer
            .start_file(&part_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body)?;
    }
    for (name, body) in [
        ("xl/charts/chart1.xml", chart_xml),
        ("xl/drawings/drawing1.xml", drawing_xml),
        ("xl/drawings/_rels/drawing1.xml.rels", drawing_rels),
    ] {
        writer
            .start_file(name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body.as_bytes())?;
    }
    if !has_sheet_rels {
        writer
            .start_file("xl/worksheets/_rels/sheet1.xml.rels", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, sheet_rels.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Write a workbook theme palette and font scheme, replacing the existing theme.
pub fn xlsx_set_theme(path: &Path, theme: &ThemeInfo) -> std::io::Result<()> {
    const SLOTS: [&str; 12] = [
        "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
        "accent6", "hlink", "folHlink",
    ];
    const DEFAULTS: [&str; 12] = [
        "000000", "FFFFFF", "44546A", "E7E6E6", "4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5",
        "70AD47", "0563C1", "954F72",
    ];
    for color in &theme.colors {
        let valid = (color.rgb.len() == 6 || color.rgb.len() == 8)
            && color.rgb.chars().all(|ch| ch.is_ascii_hexdigit());
        if !valid {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("theme color {:?} must be 6 or 8 hex digits", color.rgb),
            ));
        }
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"csvx\"><a:themeElements><a:clrScheme name=\"csvx\">",
    );
    for (slot, fallback) in SLOTS.iter().zip(DEFAULTS.iter()) {
        let rgb = theme
            .colors
            .iter()
            .find(|color| color.slot == *slot)
            .map(|color| color.rgb.as_str())
            .unwrap_or(fallback);
        xml.push_str(&format!(
            "<a:{slot}><a:srgbClr val=\"{}\"/></a:{slot}>",
            xml_attribute(rgb)
        ));
    }
    xml.push_str("</a:clrScheme><a:fontScheme name=\"csvx\"><a:majorFont><a:latin typeface=\"");
    xml.push_str(&xml_attribute(
        theme.major_font.as_deref().unwrap_or("Calibri Light"),
    ));
    xml.push_str("\"/></a:majorFont><a:minorFont><a:latin typeface=\"");
    xml.push_str(&xml_attribute(
        theme.minor_font.as_deref().unwrap_or("Calibri"),
    ));
    xml.push_str("\"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>");
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut workbook_rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels")
        .unwrap_or_else(|_| "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".to_string());
    let mut content_types = read_entry(&mut archive, "[Content_Types].xml")?;
    if !workbook_rels.contains("relationships/theme") {
        workbook_rels = workbook_rels.replace(
            "</Relationships>",
            "<Relationship Id=\"rIdTheme\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"theme/theme1.xml\"/></Relationships>",
        );
    }
    if !content_types.contains("theme+xml") {
        content_types = content_types.replace(
            "</Types>",
            "<Override PartName=\"/xl/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>",
        );
    }
    let temp = path.with_extension("theme.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_theme = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let body = if name == "xl/_rels/workbook.xml.rels" {
            workbook_rels.as_bytes()
        } else if name == "[Content_Types].xml" {
            content_types.as_bytes()
        } else if name == "xl/theme/theme1.xml" {
            wrote_theme = true;
            xml.as_bytes()
        } else {
            &buffer[..]
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body)?;
    }
    if !wrote_theme {
        writer
            .start_file("xl/theme/theme1.xml", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Apply one border style and color to all four sides of existing cells.
pub fn xlsx_set_cell_border(
    path: &Path,
    cells: &[String],
    style: &str,
    rgb: &str,
) -> std::io::Result<()> {
    if !["thin", "medium", "thick", "dashed", "dotted", "double"].contains(&style) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "border style must be thin/medium/thick/dashed/dotted/double",
        ));
    }
    if !((rgb.len() == 6 || rgb.len() == 8) && rgb.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "border color must be 6 or 8 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let xf_tags = style_xf_tags(&styles_xml);
    for cell in cells {
        let cell = cell.trim().to_ascii_uppercase();
        let marker = format!("<c r=\"{cell}\"");
        let Some(start) = sheet_xml.find(&marker) else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("cell {cell:?} does not exist"),
            ));
        };
        let tail = &sheet_xml[start..];
        let Some(open) = tail.find('>') else {
            return Err(invalid("malformed cell tag"));
        };
        let cell_tag = &tail[..open];
        let style_index = tag_attribute(cell_tag, "s")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let base_xf = xf_tags.get(style_index).cloned().unwrap_or_default();
        let border_count = xml_count(&styles_xml, "borders");
        let color = format!("<color rgb=\"{}\"/>", xml_attribute(rgb));
        let side = |name: &str| format!("<{name} style=\"{style}\">{color}</{name}>");
        let border_xml = format!(
            "<border diagonalUp=\"0\" diagonalDown=\"0\">{}{}{}{}<diagonal/></border>",
            side("left"),
            side("right"),
            side("top"),
            side("bottom")
        );
        styles_xml = append_counted(&styles_xml, "borders", border_count, &border_xml);
        let font_id = tag_attribute(&base_xf, "fontId")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let fill_id = tag_attribute(&base_xf, "fillId")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let xf_count = xml_count(&styles_xml, "cellXfs");
        let xf = format!(
            "<xf numFmtId=\"0\" fontId=\"{font_id}\" fillId=\"{fill_id}\" borderId=\"{border_count}\" applyFont=\"1\" applyBorder=\"1\"/>"
        );
        styles_xml = append_counted(&styles_xml, "cellXfs", xf_count, &xf);
        let mut replacement = cell_tag.to_string();
        if tag_attribute(cell_tag, "s").is_some() {
            replacement = replace_attribute(&replacement, "s", &xf_count.to_string());
        } else {
            replacement = format!("{cell_tag} s=\"{xf_count}\"");
        }
        let suffix = &sheet_xml[start + open..];
        sheet_xml = format!("{}{replacement}{suffix}", &sheet_xml[..start]);
    }
    let temp = path.with_extension("border.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    if !wrote_styles {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Apply a font color (RRGGBB or AARRGGBB) to existing cells.
pub fn xlsx_set_font_color(path: &Path, cells: &[String], rgb: &str) -> std::io::Result<()> {
    if !((rgb.len() == 6 || rgb.len() == 8) && rgb.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "font color must be 6 or 8 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let xf_tags = style_xf_tags(&styles_xml);
    for cell in cells {
        let cell = cell.trim().to_ascii_uppercase();
        let marker = format!("<c r=\"{cell}\"");
        let Some(start) = sheet_xml.find(&marker) else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("cell {cell:?} does not exist"),
            ));
        };
        let tail = &sheet_xml[start..];
        let Some(open) = tail.find('>') else {
            return Err(invalid("malformed cell tag"));
        };
        let cell_tag = &tail[..open];
        let style_index = tag_attribute(cell_tag, "s")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let base_xf = xf_tags.get(style_index).cloned().unwrap_or_default();
        let font_id = tag_attribute(&base_xf, "fontId")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let current = style_fonts(&styles_xml)
            .get(font_id)
            .cloned()
            .unwrap_or_default();
        let font_count = xml_count(&styles_xml, "fonts");
        let mut font_xml = String::from("<font><sz val=\"11\"/>");
        if current.bold {
            font_xml.push_str("<b/>");
        }
        if current.italic {
            font_xml.push_str("<i/>");
        }
        font_xml.push_str(&format!(
            "<color rgb=\"{}\"/><name val=\"{}\"/></font>",
            xml_attribute(rgb),
            xml_attribute(current.name.as_deref().unwrap_or("Calibri"))
        ));
        styles_xml = append_counted(&styles_xml, "fonts", font_count, &font_xml);
        let fill_id = tag_attribute(&base_xf, "fillId")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let border_id = tag_attribute(&base_xf, "borderId")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let xf_count = xml_count(&styles_xml, "cellXfs");
        let base_attributes = base_xf
            .get(..base_xf.find('>').unwrap_or(base_xf.len()))
            .unwrap_or("<xf")
            .trim_end_matches("/>")
            .to_string();
        let mut xf_attributes = replace_attribute(
            &format!("{base_attributes}>"),
            "fontId",
            &font_count.to_string(),
        );
        if tag_attribute(&xf_attributes, "fillId").is_none() {
            xf_attributes = xf_attributes.replacen(
                ">",
                &format!(" fillId=\"{fill_id}\" borderId=\"{border_id}\" applyFont=\"1\">"),
                1,
            );
        } else {
            xf_attributes = xf_attributes.replacen(">", " applyFont=\"1\">", 1);
        }
        styles_xml = append_counted(
            &styles_xml,
            "cellXfs",
            xf_count,
            &format!("{xf_attributes}</xf>"),
        );
        let mut replacement = cell_tag.to_string();
        if tag_attribute(cell_tag, "s").is_some() {
            replacement = replace_attribute(&replacement, "s", &xf_count.to_string());
        } else {
            replacement = format!("{cell_tag} s=\"{xf_count}\"");
        }
        let suffix = &sheet_xml[start + open..];
        sheet_xml = format!("{}{replacement}{suffix}", &sheet_xml[..start]);
    }
    let temp = path.with_extension("color.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    if !wrote_styles {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Alignment to apply to one existing cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellAlignmentSpec {
    pub cell: String,
    /// left/center/right/general/justify/fill.
    pub horizontal: Option<String>,
    /// top/center/bottom/justify/distributed.
    pub vertical: Option<String>,
    pub wrap: bool,
}

/// Apply alignment and wrap settings to existing cells in the first worksheet.
pub fn xlsx_set_cell_alignment(
    path: &Path,
    alignments: &[CellAlignmentSpec],
) -> std::io::Result<()> {
    if alignments.is_empty() {
        return Ok(());
    }
    for spec in alignments {
        if let Some(value) = spec.horizontal.as_deref() {
            if !["left", "center", "right", "general", "justify", "fill"].contains(&value) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "horizontal alignment must be left/center/right/general/justify/fill",
                ));
            }
        }
        if let Some(value) = spec.vertical.as_deref() {
            if !["top", "center", "bottom", "justify", "distributed"].contains(&value) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "vertical alignment must be top/center/bottom/justify/distributed",
                ));
            }
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let xf_tags = style_xf_tags(&styles_xml);
    for spec in alignments {
        let cell = spec.cell.to_ascii_uppercase();
        let marker = format!("<c r=\"{cell}\"");
        let Some(start) = sheet_xml.find(&marker) else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("cell {cell:?} does not exist"),
            ));
        };
        let tail = &sheet_xml[start..];
        let Some(open) = tail.find('>') else {
            return Err(invalid("malformed cell tag"));
        };
        let cell_tag = &tail[..open];
        let style_index = tag_attribute(cell_tag, "s")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let base_xf = xf_tags.get(style_index).cloned().unwrap_or_else(|| {
            "<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/>".to_string()
        });
        let base_open_end = base_xf.find('>').unwrap_or(base_xf.len());
        let mut attributes = base_xf[..base_open_end].to_string();
        attributes = attributes.replace(" applyAlignment=\"1\"", "");
        if !attributes.ends_with('>') {
            attributes.push('>');
        }
        attributes = attributes.replacen(">", " applyAlignment=\"1\">", 1);
        let mut alignment = String::from("<alignment");
        if let Some(horizontal) = spec.horizontal.as_deref() {
            alignment.push_str(&format!(" horizontal=\"{horizontal}\""));
        }
        if let Some(vertical) = spec.vertical.as_deref() {
            alignment.push_str(&format!(" vertical=\"{vertical}\""));
        }
        if spec.wrap {
            alignment.push_str(" wrapText=\"1\"");
        }
        alignment.push_str("/>");
        let body = format!("{attributes}{alignment}</xf>");
        let xf_count = xml_count(&styles_xml, "cellXfs");
        styles_xml = append_counted(&styles_xml, "cellXfs", xf_count, &body);
        let mut replacement = cell_tag.to_string();
        if tag_attribute(cell_tag, "s").is_some() {
            replacement = replace_attribute(&replacement, "s", &xf_count.to_string());
        } else {
            replacement = format!("{cell_tag} s=\"{xf_count}\"");
        }
        let suffix = &sheet_xml[start + open..];
        sheet_xml = format!("{}{replacement}{suffix}", &sheet_xml[..start]);
    }
    let temp = path.with_extension("align.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let body = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes()
        } else {
            &buffer[..]
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body)?;
    }
    if !wrote_styles {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Alignment of one cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellAlignment {
    pub cell: String,
    pub horizontal: Option<String>,
    pub vertical: Option<String>,
    pub wrap: bool,
}

/// Read horizontal/vertical alignment and wrap for requested cells.
pub fn xlsx_cell_alignment(
    input: &Path,
    sheet: Option<&str>,
    cells: &[String],
) -> std::io::Result<Vec<CellAlignment>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| invalid("xlsx sheet has no relationship target"))?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let styles_xml = read_entry(&mut archive, "xl/styles.xml").unwrap_or_default();
    let xf_tags = style_xf_tags(&styles_xml);
    let mut out = Vec::new();
    for cell in cells {
        let cell = cell.trim().to_ascii_uppercase();
        if cell.is_empty() {
            continue;
        }
        let marker = format!("<c r=\"{cell}\"");
        let tag = sheet_xml.find(&marker).map(|start| {
            let tail = &sheet_xml[start..];
            let open = tail.find('>').unwrap_or(tail.len());
            &tail[..open]
        });
        let index = tag
            .and_then(|tag| tag_attribute(tag, "s"))
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0);
        let xf = xf_tags.get(index).map(|tag| tag.as_str()).unwrap_or("");
        out.push(CellAlignment {
            cell,
            horizontal: tag_attribute(xf, "horizontal"),
            vertical: tag_attribute(xf, "vertical"),
            wrap: tag_attribute(xf, "wrapText").as_deref() == Some("1"),
        });
    }
    Ok(out)
}

fn style_xf_tags(xml: &str) -> Vec<String> {
    let Some(start) = xml.find("<cellXfs") else {
        return Vec::new();
    };
    let end = xml[start..]
        .find("</cellXfs>")
        .map(|end| start + end)
        .unwrap_or(xml.len());
    let block = &xml[start..end];
    let mut out = Vec::new();
    let mut rest = block;
    while let Some(pos) = rest.find("<xf ") {
        let tail = &rest[pos..];
        let Some(open) = tail.find('>') else {
            break;
        };
        if tail[..=open].ends_with("/>") {
            out.push(tail[..=open].to_string());
            rest = &tail[open + 1..];
            continue;
        }
        let Some(close) = tail.find("</xf>") else {
            out.push(tail[..=open].to_string());
            rest = &tail[open + 1..];
            continue;
        };
        out.push(tail[..close + 5].to_string());
        rest = &tail[close + 5..];
    }
    out
}

/// Style to apply to one existing cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellStyleSpec {
    pub cell: String,
    pub font: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub fill: Option<String>,
    pub border: bool,
}

/// Apply a font name to existing cells in the first worksheet.
pub fn xlsx_set_cell_font_name(path: &Path, cells: &[String], name: &str) -> std::io::Result<()> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "font name must be 1-64 characters",
        ));
    }
    if cells.is_empty() {
        return Ok(());
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut styles = read_entry(&mut archive, "xl/styles.xml")?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let font_index = {
        let fonts_start = styles
            .find("<fonts")
            .ok_or_else(|| invalid("styles.xml has no fonts block"))?;
        let open_end = styles[fonts_start..]
            .find('>')
            .map(|offset| fonts_start + offset + 1)
            .ok_or_else(|| invalid("malformed fonts tag"))?;
        let close = styles[open_end..]
            .find("</fonts>")
            .map(|offset| open_end + offset)
            .ok_or_else(|| invalid("fonts is not closed"))?;
        let inner = &styles[open_end..close];
        let name_re = Regex::new(r#"<name val="([^"]+)""#).unwrap();
        let mut index = None;
        for (position, font) in inner.split("<font>").enumerate().skip(1) {
            if let Some(found) = name_re.captures(font) {
                if found[1].eq_ignore_ascii_case(name) {
                    index = Some((position - 1) as u32);
                    break;
                }
            }
        }
        let count = inner.matches("<font>").count() as u32;
        let resolved = match index {
            Some(found) => found,
            None => {
                let entry = format!(
                    "<font><sz val=\"11\"/><name val=\"{}\"/><family val=\"2\"/></font>",
                    xml_attribute(name)
                );
                let open_tag = &styles[fonts_start..open_end];
                let updated_open = replace_attribute(open_tag, "count", &(count + 1).to_string());
                let updated_inner = format!("{inner}{entry}");
                styles = format!(
                    "{}{}{}{}",
                    &styles[..fonts_start],
                    updated_open,
                    updated_inner,
                    &styles[close..]
                );
                count
            }
        };
        resolved
    };
    let xf = format!(
        "<xf numFmtId=\"0\" fontId=\"{font_index}\" fillId=\"0\" borderId=\"0\" applyFont=\"1\"/>"
    );
    let style_index = {
        let xfs_start = styles
            .find("<cellXfs")
            .ok_or_else(|| invalid("styles.xml has no cellXfs block"))?;
        let open_end = styles[xfs_start..]
            .find('>')
            .map(|offset| xfs_start + offset + 1)
            .ok_or_else(|| invalid("malformed cellXfs tag"))?;
        let close = styles[open_end..]
            .find("</cellXfs>")
            .map(|offset| open_end + offset)
            .ok_or_else(|| invalid("cellXfs is not closed"))?;
        let inner = &styles[open_end..close];
        let count = inner.matches("<xf ").count() as u32;
        let open_tag = &styles[xfs_start..open_end];
        let updated_open = replace_attribute(open_tag, "count", &(count + 1).to_string());
        let updated_inner = format!("{inner}{xf}");
        styles = format!(
            "{}{}{}{}",
            &styles[..xfs_start],
            updated_open,
            updated_inner,
            &styles[close..]
        );
        count
    };
    let cell_re = Regex::new(r#"r="([A-Z]+[0-9]+)""#).unwrap();
    let mut found = 0usize;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in cell_re.captures_iter(&sheet_xml) {
        let matched = capture.get(0).unwrap();
        let cell = &capture[1];
        if !cells.iter().any(|wanted| wanted.eq_ignore_ascii_case(cell)) {
            continue;
        }
        let tag_start = sheet_xml[..matched.start()]
            .rfind('<')
            .ok_or_else(|| invalid("cell tag not found"))?;
        let tag_end = sheet_xml[matched.start()..]
            .find('>')
            .map(|offset| matched.start() + offset)
            .ok_or_else(|| invalid("cell tag is not closed"))?;
        output.push_str(&sheet_xml[last..tag_start]);
        let tag = &sheet_xml[tag_start..=tag_end];
        let updated = if tag.contains(" s=\"") {
            replace_attribute(tag, "s", &style_index.to_string())
        } else {
            tag.replacen("<c ", &format!("<c s=\"{style_index}\" "), 1)
        };
        output.push_str(&updated);
        last = tag_end + 1;
        found += 1;
    }
    output.push_str(&sheet_xml[last..]);
    if found == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "worksheet has none of the requested cells",
        ));
    }
    sheet_xml = output;
    let temp = path.with_extension("fontname.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = match part.as_str() {
            "xl/styles.xml" => styles.as_bytes().to_vec(),
            "xl/worksheets/sheet1.xml" => sheet_xml.as_bytes().to_vec(),
            _ => buffer,
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Apply an Excel number-format code to existing cells in the first worksheet.
pub fn xlsx_set_cell_number_format(
    path: &Path,
    cells: &[String],
    code: &str,
) -> std::io::Result<()> {
    let code = code.trim();
    if code.is_empty() || code.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "number format code must be 1-255 characters",
        ));
    }
    if cells.is_empty() {
        return Ok(());
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut styles = read_entry(&mut archive, "xl/styles.xml")?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let builtin = match code {
        "0" => Some(1u32),
        "0.00" => Some(2),
        "#,##0" => Some(3),
        "#,##0.00" => Some(4),
        "0%" => Some(9),
        "0.00%" => Some(10),
        "m/d/yy" => Some(14),
        "mm-dd-yy" => Some(14),
        "m/d/yy h:mm" => Some(22),
        "@" => Some(49),
        _ => None,
    };
    let num_fmt_id = match builtin {
        Some(id) => id,
        None => {
            let ids: Vec<u32> = Regex::new(r#"numFmtId="([0-9]+)""#)
                .unwrap()
                .captures_iter(&styles)
                .filter_map(|capture| capture[1].parse::<u32>().ok())
                .collect();
            let id = ids.iter().copied().max().unwrap_or(163).max(163) + 1;
            let entry = format!(
                "<numFmt numFmtId=\"{id}\" formatCode=\"{}\"/>",
                xml_attribute(code)
            );
            if styles.contains("<numFmts") {
                styles = styles.replacen("</numFmts>", &format!("{entry}</numFmts>"), 1);
            } else {
                styles = styles.replacen(
                    "<cellStyleXfs",
                    &format!("<numFmts count=\"1\">{entry}</numFmts><cellStyleXfs"),
                    1,
                );
            }
            id
        }
    };
    let xf = format!(
        "<xf numFmtId=\"{num_fmt_id}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" applyNumberFormat=\"1\"/>"
    );
    let style_index = {
        let xfs_start = styles
            .find("<cellXfs")
            .ok_or_else(|| invalid("styles.xml has no cellXfs block"))?;
        let open_end = styles[xfs_start..]
            .find('>')
            .map(|offset| xfs_start + offset + 1)
            .ok_or_else(|| invalid("malformed cellXfs tag"))?;
        let close = styles[open_end..]
            .find("</cellXfs>")
            .map(|offset| open_end + offset)
            .ok_or_else(|| invalid("cellXfs is not closed"))?;
        let inner = &styles[open_end..close];
        let count = inner.matches("<xf ").count() as u32;
        let open_tag = &styles[xfs_start..open_end];
        let updated_open = replace_attribute(open_tag, "count", &(count + 1).to_string());
        let updated_inner = format!("{inner}{xf}");
        styles = format!(
            "{}{}{}{}",
            &styles[..xfs_start],
            updated_open,
            updated_inner,
            &styles[close..]
        );
        count
    };
    let cell_re = Regex::new(r#"r="([A-Z]+[0-9]+)""#).unwrap();
    let mut found = 0usize;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in cell_re.captures_iter(&sheet_xml) {
        let matched = capture.get(0).unwrap();
        let cell = &capture[1];
        if !cells.iter().any(|wanted| wanted.eq_ignore_ascii_case(cell)) {
            continue;
        }
        let tag_start = sheet_xml[..matched.start()]
            .rfind('<')
            .ok_or_else(|| invalid("cell tag not found"))?;
        output.push_str(&sheet_xml[last..tag_start]);
        let tag_end = sheet_xml[matched.start()..]
            .find('>')
            .map(|offset| matched.start() + offset)
            .ok_or_else(|| invalid("cell tag is not closed"))?;
        let tag = &sheet_xml[tag_start..=tag_end];
        let mut updated = tag.to_string();
        if tag.contains(" s=\"") {
            updated = replace_attribute(tag, "s", &style_index.to_string());
        } else {
            updated = updated.replacen("<c ", &format!("<c s=\"{style_index}\" "), 1);
        }
        output.push_str(&updated);
        last = tag_end + 1;
        found += 1;
    }
    output.push_str(&sheet_xml[last..]);
    if found == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "worksheet has none of the requested cells",
        ));
    }
    sheet_xml = output;
    let temp = path.with_extension("numfmt.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = match part.as_str() {
            "xl/styles.xml" => {
                wrote_styles = true;
                styles.as_bytes().to_vec()
            }
            "xl/worksheets/sheet1.xml" => sheet_xml.as_bytes().to_vec(),
            _ => buffer,
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    if !wrote_styles {
        return Err(invalid("workbook has no styles.xml"));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Apply font/fill/border styles to existing cells in the first worksheet.
pub fn xlsx_set_cell_styles(path: &Path, styles: &[CellStyleSpec]) -> std::io::Result<()> {
    if styles.is_empty() {
        return Ok(());
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    for style in styles {
        let font = style.font.clone().unwrap_or_else(|| "Calibri".to_string());
        if style.fill.as_deref().is_some_and(|fill| {
            !((fill.len() == 6 || fill.len() == 8) && fill.chars().all(|ch| ch.is_ascii_hexdigit()))
        }) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "cell fill must be 6 or 8 hex digits",
            ));
        }
        let font_count = xml_count(&styles_xml, "fonts");
        let fill_count = xml_count(&styles_xml, "fills");
        let border_count = xml_count(&styles_xml, "borders");
        let xf_count = xml_count(&styles_xml, "cellXfs");
        let mut font_xml = String::from("<font><sz val=\"11\"/>");
        if style.bold {
            font_xml.push_str("<b/>");
        }
        if style.italic {
            font_xml.push_str("<i/>");
        }
        font_xml.push_str(&format!("<name val=\"{}\"/></font>", xml_attribute(&font)));
        styles_xml = append_counted(&styles_xml, "fonts", font_count, &font_xml);
        let fill_xml = match style.fill.as_deref() {
            Some(fill) => format!(
                "<fill><patternFill patternType=\"solid\"><fgColor rgb=\"{}\"/></patternFill></fill>",
                xml_attribute(fill)
            ),
            None => "<fill><patternFill patternType=\"none\"/></fill>".to_string(),
        };
        styles_xml = append_counted(&styles_xml, "fills", fill_count, &fill_xml);
        let border_xml = if style.border {
            "<border><left style=\"thin\"><color rgb=\"FF000000\"/></left><right style=\"thin\"/><top style=\"thin\"/><bottom style=\"thin\"/></border>".to_string()
        } else {
            "<border><left/><right/><top/><bottom/></border>".to_string()
        };
        styles_xml = append_counted(&styles_xml, "borders", border_count, &border_xml);
        let xf_xml = format!(
            "<xf numFmtId=\"0\" fontId=\"{font_count}\" fillId=\"{fill_count}\" borderId=\"{border_count}\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\"/>"
        );
        styles_xml = append_counted(&styles_xml, "cellXfs", xf_count, &xf_xml);
        let marker = format!(
            "<c r=\"{}\"",
            xml_attribute(&style.cell.to_ascii_uppercase())
        );
        let Some(start) = sheet_xml.find(&marker) else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("cell {:?} does not exist", style.cell),
            ));
        };
        let tail = &sheet_xml[start..];
        let Some(open) = tail.find('>') else {
            return Err(invalid("malformed cell tag"));
        };
        let tag = &tail[..open];
        let mut replacement = tag.to_string();
        if tag_attribute(tag, "s").is_some() {
            replacement = replace_attribute(&replacement, "s", &xf_count.to_string());
        } else {
            replacement = format!("{tag} s=\"{xf_count}\"");
        }
        let prefix = &sheet_xml[..start];
        let suffix = &sheet_xml[start + open..];
        sheet_xml = format!("{prefix}{replacement}{suffix}");
    }
    let temp = path.with_extension("styles.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let body = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes()
        } else {
            &buffer[..]
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body)?;
    }
    if !wrote_styles {
        writer
            .start_file("xl/styles.xml", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, styles_xml.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn replace_attribute(tag: &str, name: &str, value: &str) -> String {
    let marker = format!(" {name}=\"");
    if let Some(start) = tag.find(&marker) {
        let value_start = start + marker.len();
        if let Some(end) = tag[value_start..].find('"') {
            return format!(
                "{}{}{}",
                &tag[..value_start],
                xml_attribute(value),
                &tag[value_start + end..]
            );
        }
    }
    tag.to_string()
}

fn xml_count(xml: &str, tag: &str) -> usize {
    let marker = format!("<{tag} count=\"");
    xml.find(&marker)
        .and_then(|start| {
            let value = &xml[start + marker.len()..];
            value
                .find('"')
                .and_then(|end| value[..end].parse::<usize>().ok())
        })
        .unwrap_or(0)
}

fn append_counted(xml: &str, tag: &str, count: usize, addition: &str) -> String {
    let marker = format!("<{tag} count=\"{count}\"");
    let closing = format!("</{tag}>");
    xml.replacen(&marker, &format!("<{tag} count=\"{}\"", count + 1), 1)
        .replacen(&closing, &format!("{addition}</{tag}>"), 1)
}

/// Effective font, fill and border of one cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellStyle {
    pub cell: String,
    pub font: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub color: Option<String>,
    pub fill: Option<String>,
    pub border: bool,
    pub border_style: Option<String>,
    pub border_color: Option<String>,
}

/// Read cell styles (font/fill/border) for requested cell references.
pub fn xlsx_cell_styles(
    input: &Path,
    sheet: Option<&str>,
    cells: &[String],
) -> std::io::Result<Vec<CellStyle>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| invalid("xlsx sheet has no relationship target"))?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let styles_xml = read_entry(&mut archive, "xl/styles.xml").unwrap_or_default();
    let fonts = style_fonts(&styles_xml);
    let fills = style_fills(&styles_xml);
    let borders = style_borders(&styles_xml);
    let xfs = style_xfs(&styles_xml);
    let mut out = Vec::new();
    for cell in cells {
        let cell = cell.trim().to_ascii_uppercase();
        if cell.is_empty() {
            continue;
        }
        let marker = format!("<c r=\"{cell}\"");
        let style = if let Some(start) = sheet_xml.find(&marker) {
            let tail = &sheet_xml[start..];
            let open = tail.find('>').unwrap_or(tail.len());
            let tag = &tail[..open];
            let index = tag_attribute(tag, "s")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0);
            xfs.get(index).copied().unwrap_or_default()
        } else {
            (0, 0, 0)
        };
        let (font_id, fill_id, border_id) = style;
        let font = fonts.get(font_id).cloned().unwrap_or_default();
        out.push(CellStyle {
            cell,
            font: font.name,
            bold: font.bold,
            italic: font.italic,
            color: font.color,
            fill: fills.get(fill_id).cloned().unwrap_or_default(),
            border: borders
                .get(border_id)
                .map(|border| border.drawn)
                .unwrap_or(false),
            border_style: borders
                .get(border_id)
                .and_then(|border| border.style.clone()),
            border_color: borders
                .get(border_id)
                .and_then(|border| border.color.clone()),
        });
    }
    Ok(out)
}

#[derive(Default, Clone)]
struct FontStyle {
    name: Option<String>,
    bold: bool,
    italic: bool,
    color: Option<String>,
}

fn style_fonts(xml: &str) -> Vec<FontStyle> {
    let Some(start) = xml.find("<fonts") else {
        return Vec::new();
    };
    let end = xml[start..]
        .find("</fonts>")
        .map(|end| start + end)
        .unwrap_or(xml.len());
    let block = &xml[start..end];
    let mut out = Vec::new();
    let mut rest = block;
    while let Some(pos) = rest.find("<font") {
        let tail = &rest[pos..];
        if let Some(rest_tail) = tail.strip_prefix("<fonts") {
            rest = rest_tail;
            continue;
        }
        let Some(close) = tail.find("</font>") else {
            break;
        };
        let body = &tail[..close];
        out.push(FontStyle {
            name: tag_attribute(body, "name").or_else(|| {
                body.find("<name").and_then(|name_start| {
                    let name_tail = &body[name_start..];
                    let open = name_tail.find('>')?;
                    tag_attribute(&name_tail[..=open], "val")
                })
            }),
            bold: body.contains("<b/>") || body.contains("<b "),
            italic: body.contains("<i/>") || body.contains("<i "),
            color: body.find("<color").and_then(|color_start| {
                let color_tail = &body[color_start..];
                let open = color_tail.find('>')?;
                tag_attribute(&color_tail[..=open], "rgb")
            }),
        });
        rest = &tail[close + 7..];
    }
    out
}

fn style_fills(xml: &str) -> Vec<Option<String>> {
    let Some(start) = xml.find("<fills") else {
        return Vec::new();
    };
    let end = xml[start..]
        .find("</fills>")
        .map(|end| start + end)
        .unwrap_or(xml.len());
    let block = &xml[start..end];
    let mut out = Vec::new();
    let mut rest = block;
    while let Some(pos) = rest.find("<fill>") {
        let tail = &rest[pos..];
        let Some(close) = tail.find("</fill>") else {
            break;
        };
        let body = &tail[..close];
        let rgb = body.find("<fgColor").and_then(|color_start| {
            let color_tail = &body[color_start..];
            let open = color_tail.find('>')?;
            tag_attribute(&color_tail[..=open], "rgb")
        });
        out.push(rgb);
        rest = &tail[close + 7..];
    }
    out
}

#[derive(Default, Clone)]
struct BorderStyle {
    drawn: bool,
    style: Option<String>,
    color: Option<String>,
}

fn style_borders(xml: &str) -> Vec<BorderStyle> {
    let Some(start) = xml.find("<borders") else {
        return Vec::new();
    };
    let end = xml[start..]
        .find("</borders>")
        .map(|end| start + end)
        .unwrap_or(xml.len());
    let block = &xml[start..end];
    let mut out = Vec::new();
    let mut rest = block;
    while let Some(pos) = rest.find("<border") {
        let tail = &rest[pos..];
        if let Some(rest_tail) = tail.strip_prefix("<borders") {
            rest = rest_tail;
            continue;
        }
        let Some(close) = tail.find("</border>") else {
            break;
        };
        let body = &tail[..close];
        let sides = ["left", "right", "top", "bottom", "diagonal"];
        let mut drawn = false;
        let mut style = None;
        let mut color = None;
        for side in sides {
            let marker = format!("<{side} style=\"");
            if let Some(start) = body.find(&marker) {
                let tail = &body[start..];
                let open = tail.find('>').unwrap_or(tail.len());
                let tag = &tail[..open];
                drawn = true;
                style = tag_attribute(tag, "style");
                if !tag.ends_with("/>") {
                    let end = tail.find(&format!("</{side}>")).unwrap_or(tail.len());
                    let inner = &tail[open..end];
                    if let Some(color_start) = inner.find("<color") {
                        let color_tail = &inner[color_start..];
                        let color_open = color_tail.find('>').unwrap_or(color_tail.len());
                        color = tag_attribute(&color_tail[..=color_open], "rgb");
                    }
                }
                break;
            }
        }
        out.push(BorderStyle {
            drawn,
            style,
            color,
        });
        rest = &tail[close + 9..];
    }
    out
}

fn style_xfs(xml: &str) -> Vec<(usize, usize, usize)> {
    let Some(start) = xml.find("<cellXfs") else {
        return Vec::new();
    };
    let end = xml[start..]
        .find("</cellXfs>")
        .map(|end| start + end)
        .unwrap_or(xml.len());
    let block = &xml[start..end];
    let mut out = Vec::new();
    let mut rest = block;
    while let Some(pos) = rest.find("<xf ") {
        let tail = &rest[pos..];
        let Some(open) = tail.find('>') else {
            break;
        };
        let tag = &tail[..=open];
        out.push((
            tag_attribute(tag, "fontId")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0),
            tag_attribute(tag, "fillId")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0),
            tag_attribute(tag, "borderId")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0),
        ));
        rest = &tail[open + 1..];
    }
    out
}

/// Rename one worksheet and rewrite formula references that target it.
pub fn xlsx_rename_sheet(path: &Path, old_name: &str, new_name: &str) -> std::io::Result<()> {
    let new_name = new_name.trim();
    if new_name.is_empty() || new_name.chars().count() > 31 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet name must be 1-31 characters",
        ));
    }
    if new_name
        .chars()
        .any(|ch| matches!(ch, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet name must not contain [ ] : * ? / \\",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let names = xlsx_sheet_names(path)?;
    let Some(old_name) = names
        .iter()
        .find(|name| name.eq_ignore_ascii_case(old_name))
        .cloned()
    else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no sheet with that name",
        ));
    };
    if names
        .iter()
        .any(|name| name.eq_ignore_ascii_case(new_name) && !name.eq_ignore_ascii_case(&old_name))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "another sheet already uses that name",
        ));
    }
    let marker = format!("name=\"{}\"", xml_attribute(&old_name));
    let mut new_workbook =
        workbook.replacen(&marker, &format!("name=\"{}\"", xml_attribute(new_name)), 1);
    if new_workbook == workbook {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook sheet tag could not be renamed",
        ));
    }
    for candidate in [
        format!("'{}'!", old_name.replace('\'', "''")),
        format!("{}!", old_name),
    ] {
        let replacement = format!("'{}'!", new_name.replace('\'', "''"));
        new_workbook = new_workbook.replace(&candidate, &replacement);
    }
    let temp = path.with_extension("rename.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/workbook.xml" {
            new_workbook.as_bytes().to_vec()
        } else if name.starts_with("xl/worksheets/") {
            let mut xml = String::from_utf8_lossy(&buffer).to_string();
            for candidate in [
                format!("'{}'!", old_name.replace('\'', "''")),
                format!("{}!", old_name),
            ] {
                xml = xml.replace(&candidate, &format!("'{}'!", new_name.replace('\'', "''")));
            }
            xml.into_bytes()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add one cell-value conditional formatting rule over a worksheet range.
pub fn xlsx_add_conditional_format(
    path: &Path,
    range: &str,
    formula: &str,
    color: &str,
) -> std::io::Result<()> {
    if range.trim().is_empty() || !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional range must look like A1:A5",
        ));
    }
    if formula.trim().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional formula must not be empty",
        ));
    }
    if !((color.len() == 6 || color.len() == 8) && color.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional color must be 6 or 8 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let dxf_count = xml_count(&styles_xml, "dxfs");
    let dxf = format!(
        "<dxf><font><color rgb=\"{}\"/></font></dxf>",
        xml_attribute(color)
    );
    styles_xml = if styles_xml.contains("<dxfs") {
        append_counted(&styles_xml, "dxfs", dxf_count, &dxf)
    } else {
        styles_xml.replacen(
            "</styleSheet>",
            &format!("<dxfs count=\"1\">{dxf}</dxfs></styleSheet>"),
            1,
        )
    };
    let rule_re = Regex::new(r#"<cfRule\b[^>]*>"#).unwrap();
    let priorities: Vec<u32> = rule_re
        .find_iter(&sheet_xml)
        .filter_map(|capture| tag_attribute(capture.as_str(), "priority"))
        .filter_map(|value| value.parse::<u32>().ok())
        .collect();
    let priority = priorities.into_iter().max().unwrap_or(0) + 1;
    let block = format!(
        "<conditionalFormatting sqref=\"{}\"><cfRule type=\"cellIs\" dxfId=\"{}\" priority=\"{}\" operator=\"greaterThan\" formula=\"{}\"/></conditionalFormatting>",
        xml_attribute(range),
        dxf_count,
        priority,
        xml_attribute(formula)
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    let temp = path.with_extension("cfadd.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    if !wrote_styles {
        let _ = std::fs::remove_file(&temp);
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add an Excel begins-with or ends-with text rule to one range.
pub fn xlsx_add_text_edge_rule(
    path: &Path,
    range: &str,
    mode: &str,
    text: &str,
    color: &str,
) -> std::io::Result<()> {
    if range.trim().is_empty() || !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional range must look like A1:A5",
        ));
    }
    let mode = match mode.trim().to_ascii_lowercase().as_str() {
        "begin" | "begins" | "beginswith" => "beginsWith",
        "end" | "ends" | "endswith" => "endsWith",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "text edge mode must be begins or ends",
            ))
        }
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "text edge value must not be empty",
        ));
    }
    let color = color.trim().trim_start_matches('#').to_ascii_uppercase();
    if !((color.len() == 6 || color.len() == 8) && color.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "text edge color must be 6 or 8 hex digits",
        ));
    }
    let rgb = if color.len() == 6 {
        format!("FF{color}")
    } else {
        color
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let dxf_count = xml_count(&styles_xml, "dxfs");
    let dxf = format!(
        "<dxf><fill><patternFill patternType=\"solid\"><bgColor rgb=\"{rgb}\"/><fgColor rgb=\"{rgb}\"/></patternFill></fill></dxf>"
    );
    styles_xml = if styles_xml.contains("<dxfs") {
        append_counted(&styles_xml, "dxfs", dxf_count, &dxf)
    } else {
        styles_xml.replacen(
            "</styleSheet>",
            &format!("<dxfs count=\"1\">{dxf}</dxfs></styleSheet>"),
            1,
        )
    };
    let rule_re = Regex::new(r#"<cfRule\b[^>]*>"#).unwrap();
    let priorities: Vec<u32> = rule_re
        .find_iter(&sheet_xml)
        .filter_map(|capture| tag_attribute(capture.as_str(), "priority"))
        .filter_map(|value| value.parse::<u32>().ok())
        .collect();
    let priority = priorities.into_iter().max().unwrap_or(0) + 1;
    let first_cell = range.split(':').next().unwrap_or("A1").trim().to_string();
    let length = text.chars().count();
    let formula = if mode == "beginsWith" {
        format!("LEFT({first_cell},{length})=\"{text}\"")
    } else {
        format!("RIGHT({first_cell},{length})=\"{text}\"")
    };
    let block = format!(
        "<conditionalFormatting sqref=\"{}\"><cfRule type=\"{mode}\" dxfId=\"{dxf_count}\" priority=\"{priority}\" operator=\"{mode}\" text=\"{}\" formula=\"{}\"/></conditionalFormatting>",
        xml_attribute(range),
        xml_attribute(text),
        xml_attribute(&formula)
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    let temp = path.with_extension("textedge.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    if !wrote_styles {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add an Excel contains-text conditional formatting rule to one range.
pub fn xlsx_add_contains_text_rule(
    path: &Path,
    range: &str,
    text: &str,
    color: &str,
) -> std::io::Result<()> {
    if range.trim().is_empty() || !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional range must look like A1:A5",
        ));
    }
    let text = text.trim();
    if text.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "contains-text value must not be empty",
        ));
    }
    let color = color.trim().trim_start_matches('#').to_ascii_uppercase();
    if !((color.len() == 6 || color.len() == 8) && color.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "contains-text color must be 6 or 8 hex digits",
        ));
    }
    let rgb = if color.len() == 6 {
        format!("FF{color}")
    } else {
        color
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let dxf_count = xml_count(&styles_xml, "dxfs");
    let dxf = format!(
        "<dxf><fill><patternFill patternType=\"solid\"><bgColor rgb=\"{rgb}\"/><fgColor rgb=\"{rgb}\"/></patternFill></fill></dxf>"
    );
    styles_xml = if styles_xml.contains("<dxfs") {
        append_counted(&styles_xml, "dxfs", dxf_count, &dxf)
    } else {
        styles_xml.replacen(
            "</styleSheet>",
            &format!("<dxfs count=\"1\">{dxf}</dxfs></styleSheet>"),
            1,
        )
    };
    let rule_re = Regex::new(r#"<cfRule\b[^>]*>"#).unwrap();
    let priorities: Vec<u32> = rule_re
        .find_iter(&sheet_xml)
        .filter_map(|capture| tag_attribute(capture.as_str(), "priority"))
        .filter_map(|value| value.parse::<u32>().ok())
        .collect();
    let priority = priorities.into_iter().max().unwrap_or(0) + 1;
    let first_cell = range.split(':').next().unwrap_or("A1").trim().to_string();
    let formula = format!("NOT(ISERROR(SEARCH(\"{text}\",{first_cell})))");
    let block = format!(
        "<conditionalFormatting sqref=\"{}\"><cfRule type=\"containsText\" dxfId=\"{dxf_count}\" priority=\"{priority}\" operator=\"containsText\" text=\"{}\" formula=\"{}\"/></conditionalFormatting>",
        xml_attribute(range),
        xml_attribute(text),
        xml_attribute(&formula)
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    let temp = path.with_extension("contains.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    if !wrote_styles {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add an Excel above-average conditional formatting rule to one range.
pub fn xlsx_add_above_average_rule(path: &Path, range: &str, color: &str) -> std::io::Result<()> {
    if range.trim().is_empty() || !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional range must look like A1:A5",
        ));
    }
    let color = color.trim().trim_start_matches('#').to_ascii_uppercase();
    if !((color.len() == 6 || color.len() == 8) && color.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "above-average color must be 6 or 8 hex digits",
        ));
    }
    let rgb = if color.len() == 6 {
        format!("FF{color}")
    } else {
        color
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let dxf_count = xml_count(&styles_xml, "dxfs");
    let dxf = format!(
        "<dxf><fill><patternFill patternType=\"solid\"><bgColor rgb=\"{rgb}\"/><fgColor rgb=\"{rgb}\"/></patternFill></fill></dxf>"
    );
    styles_xml = if styles_xml.contains("<dxfs") {
        append_counted(&styles_xml, "dxfs", dxf_count, &dxf)
    } else {
        styles_xml.replacen(
            "</styleSheet>",
            &format!("<dxfs count=\"1\">{dxf}</dxfs></styleSheet>"),
            1,
        )
    };
    let rule_re = Regex::new(r#"<cfRule\b[^>]*>"#).unwrap();
    let priorities: Vec<u32> = rule_re
        .find_iter(&sheet_xml)
        .filter_map(|capture| tag_attribute(capture.as_str(), "priority"))
        .filter_map(|value| value.parse::<u32>().ok())
        .collect();
    let priority = priorities.into_iter().max().unwrap_or(0) + 1;
    let block = format!(
        "<conditionalFormatting sqref=\"{}\"><cfRule type=\"aboveAverage\" dxfId=\"{dxf_count}\" priority=\"{priority}\"/></conditionalFormatting>",
        xml_attribute(range)
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    let temp = path.with_extension("aboveavg.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    if !wrote_styles {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add an Excel duplicate-values conditional formatting rule to one range.
pub fn xlsx_add_duplicate_rule(path: &Path, range: &str, color: &str) -> std::io::Result<()> {
    if range.trim().is_empty() || !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional range must look like A1:A5",
        ));
    }
    let color = color.trim().trim_start_matches('#').to_ascii_uppercase();
    if !((color.len() == 6 || color.len() == 8) && color.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "duplicate rule color must be 6 or 8 hex digits",
        ));
    }
    let rgb = if color.len() == 6 {
        format!("FF{color}")
    } else {
        color
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let dxf_count = xml_count(&styles_xml, "dxfs");
    let dxf = format!(
        "<dxf><fill><patternFill patternType=\"solid\"><bgColor rgb=\"{rgb}\"/><fgColor rgb=\"{rgb}\"/></patternFill></fill></dxf>"
    );
    styles_xml = if styles_xml.contains("<dxfs") {
        append_counted(&styles_xml, "dxfs", dxf_count, &dxf)
    } else {
        styles_xml.replacen(
            "</styleSheet>",
            &format!("<dxfs count=\"1\">{dxf}</dxfs></styleSheet>"),
            1,
        )
    };
    let rule_re = Regex::new(r#"<cfRule\b[^>]*>"#).unwrap();
    let priorities: Vec<u32> = rule_re
        .find_iter(&sheet_xml)
        .filter_map(|capture| tag_attribute(capture.as_str(), "priority"))
        .filter_map(|value| value.parse::<u32>().ok())
        .collect();
    let priority = priorities.into_iter().max().unwrap_or(0) + 1;
    let block = format!(
        "<conditionalFormatting sqref=\"{}\"><cfRule type=\"duplicateValues\" dxfId=\"{dxf_count}\" priority=\"{priority}\"/></conditionalFormatting>",
        xml_attribute(range)
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    let temp = path.with_extension("duplicate.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    if !wrote_styles {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add an Excel top-N conditional formatting rule to one range.
pub fn xlsx_add_top10_format(
    path: &Path,
    range: &str,
    rank: u32,
    color: &str,
) -> std::io::Result<()> {
    if range.trim().is_empty() || !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional range must look like A1:A5",
        ));
    }
    if !(1..=1000).contains(&rank) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "top rule rank must be 1-1000",
        ));
    }
    let color = color.trim().trim_start_matches('#').to_ascii_uppercase();
    if !((color.len() == 6 || color.len() == 8) && color.chars().all(|ch| ch.is_ascii_hexdigit())) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "top rule color must be 6 or 8 hex digits",
        ));
    }
    let rgb = if color.len() == 6 {
        format!("FF{color}")
    } else {
        color
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut styles_xml = read_entry(&mut archive, "xl/styles.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        )
    })?;
    let dxf_count = xml_count(&styles_xml, "dxfs");
    let dxf = format!(
        "<dxf><fill><patternFill patternType=\"solid\"><bgColor rgb=\"{rgb}\"/><fgColor rgb=\"{rgb}\"/></patternFill></fill></dxf>"
    );
    styles_xml = if styles_xml.contains("<dxfs") {
        append_counted(&styles_xml, "dxfs", dxf_count, &dxf)
    } else {
        styles_xml.replacen(
            "</styleSheet>",
            &format!("<dxfs count=\"1\">{dxf}</dxfs></styleSheet>"),
            1,
        )
    };
    let rule_re = Regex::new(r#"<cfRule\b[^>]*>"#).unwrap();
    let priorities: Vec<u32> = rule_re
        .find_iter(&sheet_xml)
        .filter_map(|capture| tag_attribute(capture.as_str(), "priority"))
        .filter_map(|value| value.parse::<u32>().ok())
        .collect();
    let priority = priorities.into_iter().max().unwrap_or(0) + 1;
    let block = format!(
        "<conditionalFormatting sqref=\"{}\"><cfRule type=\"top10\" dxfId=\"{dxf_count}\" priority=\"{priority}\" rank=\"{rank}\"/></conditionalFormatting>",
        xml_attribute(range)
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    let temp = path.with_extension("top10.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut wrote_styles = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/styles.xml" {
            wrote_styles = true;
            styles_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    if !wrote_styles {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "xlsx has no xl/styles.xml",
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add an Excel icon-set conditional formatting rule to one range.
pub fn xlsx_add_icon_set(path: &Path, range: &str, icon_set: &str) -> std::io::Result<()> {
    if range.trim().is_empty() || !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "conditional range must look like A1:A5",
        ));
    }
    let builtin = [
        "3Arrows",
        "3ArrowsGray",
        "3Flags",
        "3TrafficLights1",
        "3TrafficLights2",
        "3Signs",
        "3Symbols",
        "3Symbols2",
        "3Stars",
        "3Triangles",
        "4Arrows",
        "4ArrowsGray",
        "4RedToBlack",
        "4Rating",
        "4TrafficLights",
        "5Arrows",
        "5ArrowsGray",
        "5Quarters",
        "5Rating",
        "5Boxes",
    ];
    let icon_set = icon_set.trim();
    if !builtin.contains(&icon_set) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("unknown icon set {icon_set:?}"),
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let rule_re = Regex::new(r#"<cfRule\b[^>]*>"#).unwrap();
    let priorities: Vec<u32> = rule_re
        .find_iter(&sheet_xml)
        .filter_map(|capture| tag_attribute(capture.as_str(), "priority"))
        .filter_map(|value| value.parse::<u32>().ok())
        .collect();
    let priority = priorities.into_iter().max().unwrap_or(0) + 1;
    let block = format!(
        "<conditionalFormatting sqref=\"{}\"><cfRule type=\"iconSet\" priority=\"{priority}\"><iconSet iconSet=\"{}\" showValue=\"1\"><cfvo type=\"percent\" val=\"0\"/><cfvo type=\"percent\" val=\"33\"/><cfvo type=\"percent\" val=\"67\"/></iconSet></cfRule></conditionalFormatting>",
        xml_attribute(range),
        icon_set
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    let temp = path.with_extension("iconset.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove conditional formatting rules attached to one worksheet range.
pub fn xlsx_clear_conditional_formats(path: &Path, range: &str) -> std::io::Result<()> {
    let target = range.trim().replace('$', "");
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re =
        Regex::new(r#"(?s)<conditionalFormatting\b[^>]*>.*?</conditionalFormatting>"#).unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in block_re.find_iter(&sheet_xml) {
        output.push_str(&sheet_xml[last..capture.start()]);
        let block = capture.as_str();
        let open_end = block.find('>').unwrap_or(block.len());
        let tag = &block[..open_end];
        let sqref = tag_attribute(tag, "sqref")
            .unwrap_or_default()
            .replace('$', "");
        if sqref.eq_ignore_ascii_case(&target) {
            removed = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    output.push_str(&sheet_xml[last..]);
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("no conditional formatting matches {target:?}"),
        ));
    }
    sheet_xml = output;
    let temp = path.with_extension("cfclear.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Make every hidden worksheet visible again.
pub fn xlsx_show_all_sheets(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheet_re = Regex::new(r#"<sheet\b[^>]*/>"#).unwrap();
    let state_re = Regex::new(r#"\s+state="[^"]*""#).unwrap();
    let mut changed = 0usize;
    let mut output = String::with_capacity(workbook.len());
    let mut last = 0;
    for capture in sheet_re.find_iter(&workbook) {
        output.push_str(&workbook[last..capture.start()]);
        let tag = capture.as_str();
        if tag.contains("state=") {
            output.push_str(state_re.replace_all(tag, "").as_ref());
            changed += 1;
        } else {
            output.push_str(tag);
        }
        last = capture.end();
    }
    output.push_str(&workbook[last..]);
    if changed == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no hidden worksheets",
        ));
    }
    workbook = output;
    let temp = path.with_extension("showall.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/workbook.xml" {
            workbook.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read the active worksheet name from the workbook view.
pub fn xlsx_active_sheet(input: &Path) -> std::io::Result<Option<String>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheets = workbook_sheets(&workbook);
    let index = workbook
        .find("<workbookView ")
        .and_then(|pos| {
            let tail = &workbook[pos..];
            let end = tail.find('>')?;
            tag_attribute(&tail[..=end], "activeTab")
        })
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    Ok(sheets.get(index).map(|sheet| sheet.name.clone()))
}

/// Remove tab colors from every worksheet.
pub fn xlsx_clear_sheet_tab_colors(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels")?;
    let sheets = workbook_sheets(&workbook);
    let mut parts = Vec::new();
    for sheet in &sheets {
        if let Some(target) = relationship_target(&rels, &sheet.rid) {
            let normalized = if let Some(stripped) = target.strip_prefix('/') {
                stripped.to_string()
            } else if target.starts_with("xl/") {
                target
            } else {
                format!("xl/{}", target.trim_start_matches("./"))
            };
            parts.push(normalized);
        }
    }
    let mut updates = Vec::new();
    let mut removed = 0usize;
    let tab_re = Regex::new(r#"<tabColor\b[^>]*/>"#).unwrap();
    for part in &parts {
        if let Ok(xml) = read_entry(&mut archive, part) {
            let cleaned = tab_re.replace_all(&xml, "").to_string();
            if cleaned != xml {
                removed += tab_re.find_iter(&xml).count();
                updates.push((part.clone(), cleaned));
            }
        }
    }
    if removed == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no worksheet tab colors",
        ));
    }
    let temp = path.with_extension("tabclear.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = updates
            .iter()
            .find(|(part, _)| *part == name)
            .map(|(_, xml)| xml.as_bytes().to_vec())
            .unwrap_or(buffer);
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the active worksheet tab by name.
pub fn xlsx_set_active_sheet(path: &Path, name: &str) -> std::io::Result<()> {
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheets = workbook_sheets(&workbook);
    let Some(index) = sheets
        .iter()
        .position(|sheet| sheet.name.eq_ignore_ascii_case(name.trim()))
    else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("xlsx has no sheet named {name:?}"),
        ));
    };
    let mut view = String::new();
    if workbook.contains("<bookViews>") {
        workbook = if workbook.contains("<workbookView ") {
            let start = workbook.find("<workbookView ").unwrap();
            let tail = &workbook[start..];
            let end = tail.find('>').unwrap();
            let tag = &tail[..end];
            let replacement =
                replace_attribute(tag, "activeTab", &format!(" activeTab=\"{index}\""));
            let full_end = start + end + 1;
            workbook.replace_range(start..full_end, &replacement);
            workbook
        } else {
            workbook.replacen(
                "<bookViews>",
                &format!("<bookViews><workbookView activeTab=\"{index}\"/>"),
                1,
            )
        };
        if workbook.contains("<bookViews><bookViews>") {
            workbook = workbook.replacen("<bookViews><bookViews>", "<bookViews>", 1);
        }
    } else {
        view = format!("<bookViews><workbookView activeTab=\"{index}\"/></bookViews>");
        workbook = workbook.replacen("<sheets>", &format!("{view}<sheets>"), 1);
    }
    let _ = view;
    let temp = path.with_extension("active.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for zip_index in 0..archive.len() {
        let mut entry = archive.by_index(zip_index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/workbook.xml" {
            workbook.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Delete one worksheet, its workbook relationship and worksheet part.
pub fn xlsx_delete_sheet(path: &Path, sheet: &str) -> std::io::Result<()> {
    let names = xlsx_sheet_names(path)?;
    if names.len() <= 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook must keep at least one worksheet",
        ));
    }
    let Some(target_name) = names
        .iter()
        .find(|name| name.eq_ignore_ascii_case(sheet))
        .cloned()
    else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("xlsx has no sheet named {sheet:?}"),
        ));
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let workbook_rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels")?;
    let sheets = workbook_sheets(&workbook);
    let selected = select_sheet(&sheets, Some(&target_name))?;
    let rid = selected.rid.clone();
    let Some(target) = relationship_target(&workbook_rels, &rid) else {
        return Err(invalid("xlsx sheet has no relationship target"));
    };
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_tag = format!("<sheet name=\"{}\"", xml_attribute(&target_name));
    let Some(tag_start) = workbook.find(&sheet_tag) else {
        return Err(invalid("workbook sheet tag could not be found"));
    };
    let tail = &workbook[tag_start..];
    let Some(tag_end) = tail.find("/>") else {
        return Err(invalid("workbook sheet tag is malformed"));
    };
    let mut new_workbook = workbook.clone();
    new_workbook.replace_range(tag_start..tag_start + tag_end + 2, "");
    let rel_tag = format!("<Relationship Id=\"{rid}\"");
    let Some(rel_start) = workbook_rels.find(&rel_tag) else {
        return Err(invalid("workbook relationship for the sheet was not found"));
    };
    let rel_tail = &workbook_rels[rel_start..];
    let Some(rel_end) = rel_tail.find("/>") else {
        return Err(invalid("workbook relationship tag is malformed"));
    };
    let mut new_rels = workbook_rels.clone();
    new_rels.replace_range(rel_start..rel_start + rel_end + 2, "");
    let rels_part = normalized
        .rsplit_once('/')
        .map(|(dir, file)| format!("{dir}/_rels/{file}.rels"))
        .unwrap_or_default();
    let temp = path.with_extension("delete.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        if name == normalized || name == rels_part {
            continue;
        }
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/workbook.xml" {
            new_workbook.as_bytes().to_vec()
        } else if name == "xl/_rels/workbook.xml.rels" {
            new_rels.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Copy one worksheet to a new sheet at the end of the tab order.
///
/// Copies worksheet cells only; drawings/tables are dropped from the copy because their parts
/// are shared with the source sheet.
pub fn xlsx_copy_sheet(path: &Path, source: &str, new_name: &str) -> std::io::Result<()> {
    let new_name = new_name.trim();
    if new_name.is_empty() || new_name.chars().count() > 31 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet name must be 1-31 characters",
        ));
    }
    if new_name
        .chars()
        .any(|ch| matches!(ch, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet name must not contain [ ] : * ? / \\",
        ));
    }
    let names = xlsx_sheet_names(path)?;
    if names.iter().any(|name| name.eq_ignore_ascii_case(new_name)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "a sheet with that name already exists",
        ));
    }
    let Some(source_name) = names
        .iter()
        .find(|name| name.eq_ignore_ascii_case(source))
        .cloned()
    else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("xlsx has no sheet named {source:?}"),
        ));
    };
    let sheet_number = names.len() + 1;
    let copy_rid = format!("rIdCopy{sheet_number}");
    let copy_part = format!("xl/worksheets/sheet{sheet_number}.xml");
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let workbook_rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels")?;
    let sheets = workbook_sheets(&workbook);
    let selected = select_sheet(&sheets, Some(&source_name))?;
    let target = relationship_target(&workbook_rels, &selected.rid)
        .ok_or_else(|| invalid("xlsx source sheet has no relationship target"))?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let mut sheet_xml = read_entry(&mut archive, &normalized)?;
    let drawing_re = Regex::new(r#"<drawing[^>]*/>"#).unwrap();
    sheet_xml = drawing_re.replace_all(&sheet_xml, "").to_string();
    let tables_re = Regex::new(r"(?s)<tableParts[^>]*>.*?</tableParts>").unwrap();
    sheet_xml = tables_re.replace_all(&sheet_xml, "").to_string();
    let mut new_workbook = workbook.replacen(
        "</sheets>",
        &format!(
            "<sheet name=\"{}\" sheetId=\"{}\" r:id=\"{}\"/></sheets>",
            xml_attribute(new_name),
            sheet_number,
            copy_rid
        ),
        1,
    );
    let mut new_workbook_rels = workbook_rels.replacen(
        "</Relationships>",
        &format!(
            "<Relationship Id=\"{copy_rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{sheet_number}.xml\"/></Relationships>"
        ),
        1,
    );
    let _ = &mut new_workbook;
    let _ = &mut new_workbook_rels;
    let temp = path.with_extension("copy.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/workbook.xml" {
            new_workbook.as_bytes().to_vec()
        } else if name == "xl/_rels/workbook.xml.rels" {
            new_workbook_rels.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    writer
        .start_file(&copy_part, options)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::io::Write::write_all(&mut writer, sheet_xml.as_bytes())?;
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Move one worksheet to a 1-based position in the workbook tab order.
pub fn xlsx_move_sheet(path: &Path, sheet: &str, position: usize) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheet_re = Regex::new(r#"<sheet\b[^>]*>"#).unwrap();
    let tags: Vec<&str> = sheet_re
        .find_iter(&workbook)
        .map(|capture| capture.as_str())
        .collect();
    let names: Vec<String> = tags
        .iter()
        .filter_map(|tag| tag_attribute(tag, "name"))
        .collect();
    let index = names
        .iter()
        .position(|name| name.eq_ignore_ascii_case(sheet))
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("xlsx has no sheet named {sheet:?}"),
            )
        })?;
    if position == 0 || position > tags.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet position must be between 1 and the sheet count",
        ));
    }
    let mut reordered: Vec<&str> = tags.clone();
    let moved = reordered.remove(index);
    reordered.insert(position - 1, moved);
    let start = workbook
        .find("<sheets>")
        .ok_or_else(|| invalid("workbook has no sheets"))?;
    let end = workbook[start..]
        .find("</sheets>")
        .map(|offset| start + offset)
        .ok_or_else(|| invalid("workbook sheets block is not closed"))?;
    let close = end + "</sheets>".len();
    let bodies: Vec<&str> = reordered.iter().map(|tag| tag.trim()).collect();
    let rebuilt = format!("<sheets>{}</sheets>", bodies.join(""));
    let mut xml = workbook;
    xml.replace_range(start..close, &rebuilt);
    let temp = path.with_extension("order.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let body = if name == "xl/workbook.xml" {
            xml.as_bytes()
        } else {
            &buffer[..]
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// One theme color slot such as `dk1` or `accent1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeColor {
    pub slot: String,
    pub rgb: String,
}

/// Workbook theme colors and font scheme read from `theme1.xml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeInfo {
    pub name: String,
    pub colors: Vec<ThemeColor>,
    pub major_font: Option<String>,
    pub minor_font: Option<String>,
}

/// Read the workbook theme palette and font scheme.
pub fn xlsx_theme(input: &Path) -> std::io::Result<ThemeInfo> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let mut theme_path = relationship_target(&rels, "rIdTheme");
    if theme_path.is_none() {
        let mut rest = rels.as_str();
        while let Some(start) = rest.find("<Relationship ") {
            let tail = &rest[start..];
            let Some(open) = tail.find('>') else {
                break;
            };
            let tag = &tail[..=open];
            if tag_attribute(tag, "Type")
                .map(|kind| kind.ends_with("/theme"))
                .unwrap_or(false)
            {
                theme_path = tag_attribute(tag, "Target");
                break;
            }
            rest = &tail[open + 1..];
        }
    }
    let theme_path = theme_path
        .map(|target| {
            if let Some(stripped) = target.strip_prefix('/') {
                stripped.to_string()
            } else if target.starts_with("xl/") {
                target
            } else {
                format!("xl/{}", target.trim_start_matches("./"))
            }
        })
        .unwrap_or_else(|| "xl/theme/theme1.xml".to_string());
    let theme_xml = read_entry(&mut archive, &theme_path).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no theme part",
        )
    })?;
    let _ = workbook;
    Ok(parse_theme(&theme_xml))
}

fn parse_theme(theme_xml: &str) -> ThemeInfo {
    let name = theme_xml
        .find("<a:clrScheme name=\"")
        .and_then(|start| {
            let tail = &theme_xml[start..];
            let open = tail.find('>')?;
            tag_attribute(&tail[..=open], "name")
        })
        .unwrap_or_default();
    let mut colors = Vec::new();
    for slot in [
        "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
        "accent6", "hlink", "folHlink",
    ] {
        let marker = format!("<a:{slot}>");
        if let Some(start) = theme_xml.find(&marker) {
            let tail = &theme_xml[start..];
            if let Some(offset) = tail.find("val=\"") {
                let value = &tail[offset + 5..];
                if let Some(end) = value.find('"') {
                    colors.push(ThemeColor {
                        slot: slot.to_string(),
                        rgb: value[..end].to_string(),
                    });
                }
            }
        }
    }
    let font = |marker: &str| -> Option<String> {
        let start = theme_xml.find(marker)?;
        let tail = &theme_xml[start..];
        let latin = tail.find("<a:latin ")?;
        let end = tail[latin..].find('>')?;
        tag_attribute(&tail[latin..latin + end + 1], "typeface")
    };
    ThemeInfo {
        name,
        colors,
        major_font: font("<a:majorFont>"),
        minor_font: font("<a:minorFont>"),
    }
}

/// Embed one PNG/JPEG/GIF picture into the first worksheet at a top-left anchor cell.
///
/// Intended for single-file exports: it refuses workbooks that already embed a drawing.
pub fn xlsx_add_image(
    path: &Path,
    image_path: &Path,
    anchor: &str,
    width_px: u32,
    height_px: u32,
) -> std::io::Result<()> {
    const EMU_PER_PX: u64 = 9525;
    let anchor = anchor.trim().to_ascii_uppercase();
    let letters: String = anchor
        .chars()
        .take_while(|ch| ch.is_ascii_alphabetic())
        .collect();
    let digits: String = anchor.chars().skip(letters.len()).collect();
    let column = column_letters_to_number(&letters);
    let row: u32 = digits.parse().unwrap_or(0);
    if column == 0 || row == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "image anchor must be a cell reference like A1",
        ));
    }
    if width_px == 0 || height_px == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "image width and height must be positive",
        ));
    }
    let extension = image_path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let content_type = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "image must be png, jpeg or gif",
            ))
        }
    };
    let bytes = std::fs::read(image_path)?;
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|entry| entry.name().to_string())
        })
        .collect();
    if names.iter().any(|name| name.starts_with("xl/drawings/")) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook already contains drawings; adding images on top is not supported",
        ));
    }
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut sheet_rels = read_entry(&mut archive, "xl/worksheets/_rels/sheet1.xml.rels")
        .unwrap_or_else(|_| "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".to_string());
    let mut content_types = read_entry(&mut archive, "[Content_Types].xml")?;
    let media_name = format!("image1.{extension}");
    let drawing_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><xdr:oneCellAnchor><xdr:from><xdr:col>{}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:ext cx=\"{}\" cy=\"{}\"/><xdr:pic><xdr:nvPicPr><xdr:cNvPr id=\"2\" name=\"Picture 1\"/><xdr:cNvPicPr/></xdr:nvPicPr><xdr:blipFill><a:blip r:embed=\"rIdImage\"/><a:stretch><a:fillRect/></a:stretch></xdr:blipFill><xdr:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"/></xdr:spPr></xdr:pic><xdr:clientData/></xdr:oneCellAnchor></xdr:wsDr>",
        column - 1,
        row - 1,
        u64::from(width_px) * EMU_PER_PX,
        u64::from(height_px) * EMU_PER_PX,
        u64::from(width_px) * EMU_PER_PX,
        u64::from(height_px) * EMU_PER_PX
    );
    let drawing_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdImage\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/image1.png\"/></Relationships>".replace(".png", &format!(".{extension}"));
    sheet_rels = sheet_rels.replace(
        "</Relationships>",
        "<Relationship Id=\"rIdDrawing\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing\" Target=\"../drawings/drawing1.xml\"/></Relationships>",
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replace("</worksheet>", "<drawing r:id=\"rIdDrawing\"/></worksheet>");
    if !content_types.contains(&format!("Extension=\"{extension}\"")) {
        content_types = content_types.replace(
            "</Types>",
            &format!("<Default Extension=\"{extension}\" ContentType=\"{content_type}\"/></Types>"),
        );
    }
    if !content_types.contains("drawing+xml") {
        content_types = content_types.replace(
            "</Types>",
            "<Override PartName=\"/xl/drawings/drawing1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/></Types>",
        );
    }
    let temp = path.with_extension("image.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut had_sheet_rels = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/worksheets/_rels/sheet1.xml.rels" {
            had_sheet_rels = true;
            sheet_rels.as_bytes().to_vec()
        } else if name == "[Content_Types].xml" {
            content_types.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    for (name, body) in [
        ("xl/drawings/drawing1.xml", drawing_xml.as_bytes().to_vec()),
        (
            "xl/drawings/_rels/drawing1.xml.rels",
            drawing_rels.as_bytes().to_vec(),
        ),
        (&format!("xl/media/{media_name}"), bytes),
    ] {
        writer
            .start_file(name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &body)?;
    }
    if !had_sheet_rels {
        writer
            .start_file("xl/worksheets/_rels/sheet1.xml.rels", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, sheet_rels.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove one merged range from the first worksheet.
pub fn xlsx_unmerge_cells(path: &Path, range: &str) -> std::io::Result<()> {
    let target = range.trim().replace('$', "");
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let Some(start) = sheet_xml.find("<mergeCells") else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet1 has no merged cells",
        ));
    };
    let tail = &sheet_xml[start..];
    let Some(open) = tail.find('>') else {
        return Err(invalid("malformed mergeCells tag"));
    };
    let Some(close_rel) = tail.find("</mergeCells>") else {
        return Err(invalid("mergeCells block is not closed"));
    };
    let block_start = start + open + 1;
    let block_end = start + close_rel;
    let cell_re = Regex::new(r#"<mergeCell ref="[^"]*"/>"#).unwrap();
    let mut kept = Vec::new();
    let mut removed = false;
    for capture in cell_re.find_iter(&sheet_xml[block_start..block_end]) {
        let cell = capture.as_str();
        let value = tag_attribute(cell, "ref").unwrap_or_default();
        if value.eq_ignore_ascii_case(&target) {
            removed = true;
        } else {
            kept.push(cell.to_string());
        }
    }
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("no merged range matches {target:?}"),
        ));
    }
    let replacement = if kept.is_empty() {
        String::new()
    } else {
        format!(
            "<mergeCells count=\"{}\">{}</mergeCells>",
            kept.len(),
            kept.join("")
        )
    };
    let end = block_end + "</mergeCells>".len();
    sheet_xml.replace_range(start..end, &replacement);
    let temp = path.with_extension("unmerge.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add one Excel table object over an existing rectangular range.
///
/// Intended for single-file exports: refuses workbooks that already have a table on sheet1.
pub fn xlsx_add_table(
    path: &Path,
    name: &str,
    range: &str,
    columns: &[String],
) -> std::io::Result<()> {
    if name.trim().is_empty() || name.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "table name must be 1-255 characters",
        ));
    }
    if columns.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "table needs at least one column",
        ));
    }
    if !range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "table range must look like A1:C4",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut sheet_rels = read_entry(&mut archive, "xl/worksheets/_rels/sheet1.xml.rels")
        .unwrap_or_else(|_| "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".to_string());
    let mut content_types = read_entry(&mut archive, "[Content_Types].xml")?;
    if sheet_xml.contains("<tableParts") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet1 already has a table object",
        ));
    }
    let mut columns_xml = String::new();
    for (index, column) in columns.iter().enumerate() {
        columns_xml.push_str(&format!(
            "<tableColumn id=\"{}\" name=\"{}\"/>",
            index + 1,
            xml_attribute(column)
        ));
    }
    let table_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<table xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" id=\"1\" name=\"{}\" displayName=\"{}\" ref=\"{}\" totalsRowShown=\"0\"><autoFilter ref=\"{}\"/><tableColumns count=\"{}\">{}</tableColumns><tableStyleInfo name=\"TableStyleMedium2\" showFirstColumn=\"0\" showLastColumn=\"0\" showRowStripes=\"1\" showColumnStripes=\"0\"/></table>",
        xml_attribute(name),
        xml_attribute(name),
        xml_attribute(range),
        xml_attribute(range),
        columns.len(),
        columns_xml
    );
    sheet_rels = sheet_rels.replace(
        "</Relationships>",
        "<Relationship Id=\"rIdTable\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/table\" Target=\"../tables/table1.xml\"/></Relationships>",
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    let parts = "<tableParts count=\"1\"><tablePart r:id=\"rIdTable\"/></tableParts>";
    sheet_xml = if sheet_xml.contains("</worksheet>") {
        sheet_xml.replace(&format!("{parts}</worksheet>"), "</worksheet>")
    } else {
        sheet_xml
    };
    sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{parts}</worksheet>"), 1);
    if !content_types.contains("table+xml") {
        content_types = content_types.replace(
            "</Types>",
            "<Override PartName=\"/xl/tables/table1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml\"/></Types>",
        );
    }
    let temp = path.with_extension("table.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut had_sheet_rels = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/worksheets/_rels/sheet1.xml.rels" {
            had_sheet_rels = true;
            sheet_rels.as_bytes().to_vec()
        } else if name == "[Content_Types].xml" {
            content_types.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    writer
        .start_file("xl/tables/table1.xml", options)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::io::Write::write_all(&mut writer, table_xml.as_bytes())?;
    if !had_sheet_rels {
        writer
            .start_file("xl/worksheets/_rels/sheet1.xml.rels", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, sheet_rels.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellValue {
    pub cell: String,
    pub kind: String,
    pub value: String,
}

/// Read cell values (inline strings and cached numbers) from one worksheet.
pub fn xlsx_cell_values(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<CellValue>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_cell_values(&sheet_xml))
}

fn parse_cell_values(sheet_xml: &str) -> Vec<CellValue> {
    let block_re = Regex::new(r#"(?s)<c\b[^>]*r="[^"]+"[^>]*>.*?</c>"#).unwrap();
    let t_re = Regex::new(r"(?s)<t\b[^>]*>(.*?)</t>").unwrap();
    let v_re = Regex::new(r"(?s)<v\b[^>]*>(.*?)</v>").unwrap();
    let mut out = Vec::new();
    for capture in block_re.find_iter(sheet_xml) {
        let block = capture.as_str();
        let cell = tag_attribute(block, "r").unwrap_or_default();
        if cell.is_empty() {
            continue;
        }
        if tag_attribute(block, "t").as_deref() == Some("inlineStr") {
            if let Some(found) = t_re.captures(block) {
                out.push(CellValue {
                    cell,
                    kind: "inlineStr".to_string(),
                    value: xml_unescape(&found[1]),
                });
            }
            continue;
        }
        if let Some(found) = v_re.captures(block) {
            out.push(CellValue {
                cell,
                kind: if block.contains("<f") {
                    "cached".to_string()
                } else {
                    "number".to_string()
                },
                value: xml_unescape(&found[1]),
            });
        }
    }
    out
}

/// Insert a blank row before `row` (1-based), shifting later cells down.
pub fn xlsx_insert_rows(path: &Path, row: u64) -> std::io::Result<()> {
    if row == 0 || row > 1_048_576 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "row must be 1-1048576",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let row_block_re = Regex::new(r#"(?s)<row\b[^>]*r="[^"]+"[^>]*>.*?</row>"#).unwrap();
    let row_self_re = Regex::new(r#"<row\b[^>]*r="[^"]+"[^>]*/>"#).unwrap();
    let shift_row = |value: u64| if value >= row { value + 1 } else { value };
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in row_block_re.find_iter(&sheet_xml) {
        let block = capture.as_str();
        output.push_str(&sheet_xml[last..capture.start()]);
        let number = tag_attribute(block, "r")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        let shifted = shift_row(number);
        output.push_str(&format!(
            "<row r=\"{shifted}\"{}",
            &block[block.find('>').unwrap_or(block.len())..]
        ));
        last = capture.end();
    }
    output.push_str(&sheet_xml[last..]);
    let mut output2 = String::with_capacity(output.len());
    let mut last = 0;
    for capture in row_self_re.find_iter(&output) {
        let tag = capture.as_str();
        output2.push_str(&output[last..capture.start()]);
        let number = tag_attribute(tag, "r")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        let shifted = shift_row(number);
        let body = tag.strip_suffix("/>").unwrap_or(tag);
        output2.push_str(&format!(
            "{}/>",
            replace_attribute(body, "r", &shifted.to_string())
        ));
        last = capture.end();
    }
    output2.push_str(&output[last..]);
    let cell_re = Regex::new(r#"r="([A-Z]+)(\d+)""#).unwrap();
    let mut cells = String::with_capacity(output2.len());
    let mut last = 0;
    for capture in cell_re.captures_iter(&output2) {
        let matched = capture.get(0).unwrap();
        cells.push_str(&output2[last..matched.start()]);
        let number = capture[2].parse::<u64>().unwrap_or(0);
        cells.push_str(&format!("r=\"{}{}\"", &capture[1], shift_row(number)));
        last = matched.end();
    }
    cells.push_str(&output2[last..]);
    let anchor = format!("<row r=\"{}\"", row + 1);
    let insertion = match cells.find(&anchor) {
        Some(pos) => pos,
        None => cells
            .find("</sheetData>")
            .ok_or_else(|| invalid("sheet1 has no sheetData block"))?,
    };
    cells.insert_str(insertion, &format!("<row r=\"{row}\"/>"));
    let temp = path.with_extension("insertrows.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            cells.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Delete one worksheet column, moving later cells left.
pub fn xlsx_delete_column(path: &Path, column: u32) -> std::io::Result<()> {
    if column == 0 || column > 16_384 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "column must be 1-16384",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r#"(?s)<c\b[^>]*r="[^"]+"[^>]*>.*?</c>"#).unwrap();
    let cell_re = Regex::new(r#"r="([A-Z]+)(\d+)""#).unwrap();
    let self_re = Regex::new(r#"(?s)<c\b[^>]*r="[^"]+"[^>]*/>"#).unwrap();
    let mut removed = 0usize;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in block_re.find_iter(&sheet_xml) {
        output.push_str(&sheet_xml[last..capture.start()]);
        let block = capture.as_str();
        let number = cell_re
            .captures(block)
            .map(|found| column_letters_to_number(&found[1]))
            .unwrap_or(0);
        if number == column {
            removed += 1;
        } else if number > column {
            output.push_str(&shift_cell_block(block, number - 1));
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    output.push_str(&sheet_xml[last..]);
    let mut output2 = String::with_capacity(output.len());
    let mut last = 0;
    for capture in self_re.find_iter(&output) {
        output2.push_str(&output[last..capture.start()]);
        let tag = capture.as_str();
        let number = cell_re
            .captures(tag)
            .map(|found| column_letters_to_number(&found[1]))
            .unwrap_or(0);
        if number == column {
            removed += 1;
        } else if number > column {
            output2.push_str(&shift_cell_tag(tag, number - 1));
        } else {
            output2.push_str(tag);
        }
        last = capture.end();
    }
    output2.push_str(&output[last..]);
    if removed == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("worksheet has no cells in column {column}"),
        ));
    }
    let merge_re = Regex::new(r#"<mergeCell ref="([A-Z]+[0-9]+):([A-Z]+[0-9]+)""#).unwrap();
    let mut merges = String::with_capacity(output2.len());
    let mut last = 0;
    for capture in merge_re.captures_iter(&output2) {
        let matched = capture.get(0).unwrap();
        merges.push_str(&output2[last..matched.start()]);
        let shifted_start = shift_single_ref_left(&capture[1], column);
        let shifted_end = shift_single_ref_left(&capture[2], column);
        merges.push_str(&format!("<mergeCell ref=\"{shifted_start}:{shifted_end}\""));
        last = matched.end();
    }
    merges.push_str(&output2[last..]);
    let col_re = Regex::new(r#"<col\b[^>]*?/?>"#).unwrap();
    let mut cols = String::with_capacity(merges.len());
    let mut last = 0;
    for capture in col_re.find_iter(&merges) {
        let tag = capture.as_str();
        let closing = if tag.ends_with("/>") { "/>" } else { ">" };
        let body = tag.strip_suffix(closing).unwrap_or(tag);
        cols.push_str(&merges[last..capture.start()]);
        let min = tag_attribute(body, "min").and_then(|value| value.parse::<u32>().ok());
        let max = tag_attribute(body, "max").and_then(|value| value.parse::<u32>().ok());
        if let (Some(min), Some(max)) = (min, max) {
            let new_min = if min > column { min - 1 } else { min };
            let new_max = if max >= column {
                max.saturating_sub(1)
            } else {
                max
            };
            if new_max >= new_min && new_max > 0 {
                let updated = replace_attribute(
                    &replace_attribute(body, "min", &new_min.to_string()),
                    "max",
                    &new_max.to_string(),
                );
                cols.push_str(&format!("{updated}{closing}"));
            }
        } else {
            cols.push_str(tag);
        }
        last = capture.end();
    }
    cols.push_str(&merges[last..]);
    let temp = path.with_extension("deletecol.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            cols.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn shift_cell_block(block: &str, column: u32) -> String {
    let cell_re = Regex::new(r#"r="([A-Z]+)(\d+)""#).unwrap();
    if let Some(found) = cell_re.captures(block) {
        let matched = found.get(0).unwrap();
        format!(
            "{}r=\"{}{}\"{}",
            &block[..matched.start()],
            column_number_to_letters(column),
            &found[2],
            &block[matched.end()..]
        )
    } else {
        block.to_string()
    }
}

fn shift_cell_tag(tag: &str, column: u32) -> String {
    shift_cell_block(tag, column)
}

fn shift_single_ref_left(reference: &str, column: u32) -> String {
    let mut letters = String::new();
    let mut digits = String::new();
    for ch in reference.chars() {
        if ch.is_ascii_alphabetic() {
            letters.push(ch);
        } else {
            digits.push(ch);
        }
    }
    let number = column_letters_to_number(&letters);
    if number > column {
        format!("{}{digits}", column_number_to_letters(number - 1))
    } else {
        reference.to_string()
    }
}

/// Delete one or more worksheet rows, moving later cells up.
pub fn xlsx_delete_rows(path: &Path, rows: &[u64]) -> std::io::Result<()> {
    if rows.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "delete rows list is empty",
        ));
    }
    let mut targets: Vec<u64> = rows.to_vec();
    targets.sort_unstable();
    targets.dedup();
    for row in &targets {
        if *row == 0 || *row > 1_048_576 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "row number must be 1-1048576",
            ));
        }
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let row_block_re = Regex::new(r#"(?s)<row\b[^>]*r="[^"]+"[^>]*>.*?</row>"#).unwrap();
    let row_self_re = Regex::new(r#"<row\b[^>]*r="[^"]+"[^>]*/>"#).unwrap();
    let mut removed = 0usize;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in row_block_re.find_iter(&sheet_xml) {
        let block = capture.as_str();
        let row = tag_attribute(block, "r")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        output.push_str(&sheet_xml[last..capture.start()]);
        if targets.contains(&row) {
            removed += 1;
        } else {
            let shifted = row.saturating_sub(shift_count(&targets, row));
            output.push_str(&format!(
                "<row r=\"{shifted}\"{}",
                &block[block.find('>').unwrap_or(block.len())..]
            ));
        }
        last = capture.end();
    }
    output.push_str(&sheet_xml[last..]);
    let mut output2 = String::with_capacity(output.len());
    let mut last = 0;
    for capture in row_self_re.find_iter(&output) {
        let tag = capture.as_str();
        let row = tag_attribute(tag, "r")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        output2.push_str(&output[last..capture.start()]);
        if targets.contains(&row) {
            removed += 1;
        } else {
            let shifted = row.saturating_sub(shift_count(&targets, row));
            let body = tag.strip_suffix("/>").unwrap_or(tag);
            output2.push_str(&format!(
                "{}/>",
                replace_attribute(body, "r", &shifted.to_string())
            ));
        }
        last = capture.end();
    }
    output2.push_str(&output[last..]);
    let cell_re = Regex::new(r#"r="([A-Z]+)(\d+)""#).unwrap();
    let mut cells = String::with_capacity(output2.len());
    let mut last = 0;
    for capture in cell_re.captures_iter(&output2) {
        let matched = capture.get(0).unwrap();
        cells.push_str(&output2[last..matched.start()]);
        let number = capture[2].parse::<u64>().unwrap_or(0);
        let shifted = number.saturating_sub(shift_count(&targets, number));
        cells.push_str(&format!("r=\"{}{}\"", &capture[1], shifted.max(1)));
        last = matched.end();
    }
    cells.push_str(&output2[last..]);
    if removed == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "worksheet has none of the requested rows",
        ));
    }
    let temp = path.with_extension("deleteRows.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            cells.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn shift_count(targets: &[u64], row: u64) -> u64 {
    targets.iter().filter(|target| **target < row).count() as u64
}

/// Replace the value of an existing worksheet cell with an inline string.
pub fn xlsx_set_cell_value(path: &Path, cell: &str, value: &str) -> std::io::Result<()> {
    let cell = cell.trim().to_ascii_uppercase();
    if value.chars().count() > 32_767 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "cell value must be at most 32767 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r#"(?s)<c\b[^>]*r="[^"]+"[^>]*>.*?</c>"#).unwrap();
    let self_close_re = Regex::new(r#"<c\b[^>]*r="([^"]+)"[^>]*/>"#).unwrap();
    let f_re = Regex::new(r"(?s)<f\b[^>]*>.*?</f>").unwrap();
    let v_re = Regex::new(r"(?s)<v\b[^>]*>.*?</v>").unwrap();
    let is_re = Regex::new(r"(?s)<is>.*?</is>").unwrap();
    let mut found = false;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in block_re.find_iter(&sheet_xml) {
        let block = capture.as_str();
        let cell_name = tag_attribute(block, "r").unwrap_or_default();
        output.push_str(&sheet_xml[last..capture.start()]);
        if cell_name.eq_ignore_ascii_case(&cell) {
            let open_end = block.find('>').map(|offset| offset + 1).unwrap_or(0);
            let mut prefix = block[..open_end].to_string();
            prefix = prefix.replace(" t=\"inlineStr\"", "");
            prefix = prefix.replace(" t=\"str\"", "");
            prefix = prefix.replace(" t=\"s\"", "");
            prefix = prefix.replace(" t=\"b\"", "");
            if !prefix.contains(" t=") {
                prefix = prefix.replacen("<c ", "<c t=\"inlineStr\" ", 1);
            }
            let tail = &block[open_end..];
            let body = tail.strip_suffix("</c>").unwrap_or(tail);
            let mut body = f_re.replace_all(body, "").to_string();
            body = v_re.replace_all(&body, "").to_string();
            body = is_re.replace_all(&body, "").to_string();
            let new_block = format!(
                "{prefix}<is><t xml:space=\"preserve\">{}</t></is>{body}</c>",
                xml_attribute(value)
            );
            output.push_str(&new_block);
            found = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
        if found {
            break;
        }
    }
    if !found {
        let mut rebuilt = String::with_capacity(sheet_xml.len());
        let mut cursor = 0;
        for capture in self_close_re.find_iter(&sheet_xml) {
            let tag = capture.as_str();
            let cell_name = tag_attribute(tag, "r").unwrap_or_default();
            if cell_name.eq_ignore_ascii_case(&cell) {
                let open_end = tag.len().saturating_sub(2);
                let new_block = format!(
                    "{} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    &tag[..open_end],
                    xml_attribute(value)
                );
                rebuilt.push_str(&sheet_xml[cursor..capture.start()]);
                rebuilt.push_str(&new_block);
                cursor = capture.end();
                found = true;
                break;
            }
        }
        if !found {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("sheet1 has no cell {cell:?}"),
            ));
        }
        rebuilt.push_str(&sheet_xml[cursor..]);
        output = rebuilt;
    } else {
        output.push_str(&sheet_xml[last..]);
    }
    sheet_xml = output;
    let temp = path.with_extension("cellvalue.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove a formula from an existing worksheet cell.
pub fn xlsx_clear_cell_formula(path: &Path, cell: &str) -> std::io::Result<()> {
    let cell = cell.trim().to_ascii_uppercase();
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r#"(?s)<c\b[^>]*r="[^"]+"[^>]*>.*?</c>"#).unwrap();
    let f_re = Regex::new(r"(?s)<f\b[^>]*>.*?</f>").unwrap();
    let v_re = Regex::new(r"(?s)<v\b[^>]*>.*?</v>").unwrap();
    let mut cleared = false;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in block_re.find_iter(&sheet_xml) {
        let block = capture.as_str();
        let cell_name = tag_attribute(block, "r").unwrap_or_default();
        if cell_name.eq_ignore_ascii_case(&cell) {
            if !f_re.is_match(block) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("cell {cell:?} has no formula"),
                ));
            }
            let body = f_re.replace_all(block, "");
            let body = v_re.replace_all(&body, "");
            output.push_str(&sheet_xml[last..capture.start()]);
            output.push_str(&body);
            last = capture.end();
            cleared = true;
            break;
        }
        output.push_str(&sheet_xml[last..capture.start()]);
        output.push_str(block);
        last = capture.end();
    }
    if !cleared {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("sheet1 has no cell {cell:?}"),
        ));
    }
    output.push_str(&sheet_xml[last..]);
    sheet_xml = output;
    let temp = path.with_extension("clearformula.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Write one formula into an existing worksheet cell.
pub fn xlsx_set_cell_formula(path: &Path, cell: &str, formula: &str) -> std::io::Result<()> {
    let cell = cell.trim().to_ascii_uppercase();
    let formula = formula.trim();
    if formula.is_empty() || formula.chars().count() > 8192 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "formula must be 1-8192 characters",
        ));
    }
    if formula.starts_with('=') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "formula must not start with '='",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let self_close_re = Regex::new(r#"<c\b[^>]*r="([^"]+)"[^>]*/>"#).unwrap();
    let block_re = Regex::new(r#"(?s)<c\b[^>]*r="[^"]+"[^>]*>.*?</c>"#).unwrap();
    let f_re = Regex::new(r"(?s)<f\b[^>]*>.*?</f>").unwrap();
    let v_re = Regex::new(r"(?s)<v\b[^>]*>.*?</v>").unwrap();
    let mut found = false;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in block_re.find_iter(&sheet_xml) {
        let block = capture.as_str();
        let cell_name = tag_attribute(block, "r").unwrap_or_default();
        if cell_name.eq_ignore_ascii_case(&cell) {
            let open_end = block.find('>').map(|offset| offset + 1).unwrap_or(0);
            let prefix = &block[..open_end];
            let tail = &block[open_end..];
            let body = tail.strip_suffix("</c>").unwrap_or(tail);
            let mut body = f_re.replace_all(body, "").to_string();
            body = v_re.replace_all(&body, "").to_string();
            let new_block = format!("{prefix}<f>{}</f>{body}</c>", xml_attribute(formula));
            output.push_str(&sheet_xml[last..capture.start()]);
            output.push_str(&new_block);
            last = capture.end();
            found = true;
            break;
        }
        output.push_str(&sheet_xml[last..capture.start()]);
        output.push_str(block);
        last = capture.end();
    }
    if !found {
        // handle self-closing cells such as `<c r="A1" s="1"/>`
        let mut rebuilt = String::with_capacity(sheet_xml.len());
        let mut cursor = 0;
        for capture in self_close_re.find_iter(&sheet_xml) {
            let tag = capture.as_str();
            let cell_name = tag_attribute(tag, "r").unwrap_or_default();
            if cell_name.eq_ignore_ascii_case(&cell) {
                let open_end = tag.len().saturating_sub(2);
                let new_block =
                    format!("{}<f>{}</f></c>", &tag[..open_end], xml_attribute(formula));
                rebuilt.push_str(&sheet_xml[cursor..capture.start()]);
                rebuilt.push_str(&new_block);
                cursor = capture.end();
                found = true;
                break;
            }
        }
        if !found {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("sheet1 has no cell {cell:?}"),
            ));
        }
        rebuilt.push_str(&sheet_xml[cursor..]);
        output = rebuilt;
    } else {
        output.push_str(&sheet_xml[last..]);
    }
    sheet_xml = output;
    let temp = path.with_extension("formula.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Replace the title of one embedded chart.
pub fn xlsx_set_chart_title(path: &Path, name: &str, title: &str) -> std::io::Result<()> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart title must be 1-255 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let text = xml_attribute(title);
    let title_re = Regex::new(r"(?s)<c:title\b.*?</c:title>").unwrap();
    if let Some(block) = title_re.find(&chart) {
        let block = block.as_str();
        let t_re = Regex::new(r"<a:t>[^<]*</a:t>").unwrap();
        let updated = match t_re.find(block) {
            Some(found) => format!(
                "{}<a:t>{text}</a:t>{}",
                &block[..found.start()],
                &block[found.end()..]
            ),
            None => block.to_string(),
        };
        chart = chart.replacen(block, &updated, 1);
    } else {
        let chart_open = chart
            .find("<c:chart>")
            .or_else(|| chart.find("<c:chart "))
            .ok_or_else(|| invalid("chart part has no c:chart root"))?;
        let open_end = chart[chart_open..]
            .find('>')
            .map(|offset| chart_open + offset + 1)
            .ok_or_else(|| invalid("malformed c:chart tag"))?;
        let block = format!(
            "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx></c:title>"
        );
        chart.insert_str(open_end, &block);
    }
    let temp = path.with_extension("charttitle.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add or remove a linear trendline on one chart series.
pub fn xlsx_add_chart_trendline(
    path: &Path,
    name: &str,
    series: u32,
    kind: &str,
) -> std::io::Result<()> {
    let kind = kind.trim().to_ascii_lowercase();
    if !matches!(
        kind.as_str(),
        "linear" | "exp" | "log" | "poly" | "movingavg" | "none"
    ) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "trendline must be linear, exp, log, poly, movingavg, or none",
        ));
    }
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let trend_re = Regex::new(r"(?s)<c:trendline\b.*?</c:trendline>").unwrap();
    let cleaned = trend_re.replace_all(&target, "").to_string();
    let updated = if kind == "none" {
        cleaned
    } else {
        let tag = format!("<c:trendline><c:trendlineType val=\"{kind}\"/></c:trendline>");
        let anchor = cleaned
            .find("<c:cat")
            .or_else(|| cleaned.find("</c:ser>"))
            .ok_or_else(|| invalid("series has no insertion point"))?;
        format!("{}{}{}", &cleaned[..anchor], tag, &cleaned[anchor..])
    };
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("trendline.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the number format of one chart series' data labels.
pub fn xlsx_set_chart_data_label_format(
    path: &Path,
    name: &str,
    series: u32,
    format_code: &str,
) -> std::io::Result<()> {
    if format_code.trim().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "label format code must not be empty",
        ));
    }
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let dlbls_re = Regex::new(r"(?s)<c:dLbls\b.*?</c:dLbls>").unwrap();
    let numfmt_re = Regex::new(r"<c:numFmt\b[^>]*/>").unwrap();
    let num_fmt = format!(
        "<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/>",
        xml_attribute(format_code.trim())
    );
    let updated = match dlbls_re.find(&target) {
        Some(found) => {
            let block = found.as_str();
            let cleaned = numfmt_re.replace_all(block, "").to_string();
            let open_end = cleaned
                .find('>')
                .ok_or_else(|| invalid("dLbls opening tag is malformed"))?
                + 1;
            let patched = format!(
                "{}{}{}",
                &cleaned[..open_end],
                num_fmt,
                &cleaned[open_end..]
            );
            format!(
                "{}{}{}",
                &target[..found.start()],
                patched,
                &target[found.end()..]
            )
        }
        None => {
            let anchor = target
                .find("<c:cat")
                .or_else(|| target.find("</c:ser>"))
                .ok_or_else(|| invalid("series has no insertion point"))?;
            format!(
                "{}<c:dLbls><c:showVal val=\"1\"/>{num_fmt}</c:dLbls>{}",
                &target[..anchor],
                &target[anchor..]
            )
        }
    };
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("labelformat.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the font color of one chart axis.
pub fn xlsx_set_chart_axis_color(
    path: &Path,
    name: &str,
    axis: &str,
    rgb: &str,
) -> std::io::Result<()> {
    let axis = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "cat" => "catAx",
        "y" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/y",
            ))
        }
    };
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "axis color must be 6 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ax_re = Regex::new(&format!(r"(?s)<c:{axis}\b.*?</c:{axis}>")).unwrap();
    let ax_block = ax_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no {axis} block")))?;
    let txpr_re = Regex::new(r"(?s)<c:txPr\b.*?</c:txPr>").unwrap();
    let cleaned = txpr_re.replace_all(&ax_block, "").to_string();
    let closing = format!("</c:{axis}>");
    let cut = cleaned
        .rfind(&closing)
        .ok_or_else(|| invalid("axis block is not closed"))?;
    let tx_pr = format!(
        "<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>"
    );
    let updated = format!("{}{}{}", &cleaned[..cut], tx_pr, &cleaned[cut..]);
    chart = chart.replacen(&ax_block, &updated, 1);
    let temp = path.with_extension("axiscount.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the title font color of one chart.
pub fn xlsx_set_chart_title_color(path: &Path, name: &str, rgb: &str) -> std::io::Result<()> {
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "title color must be 6 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let tx_pr = format!(
        "<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>"
    );
    let txpr_re = Regex::new(r"(?s)<c:txPr\b.*?</c:txPr>").unwrap();
    let title_re = Regex::new(r"(?s)<c:title\b.*?</c:title>").unwrap();
    let updated = match title_re.find(&chart) {
        Some(found) => {
            let block = found.as_str();
            let cleaned = txpr_re.replace_all(block, "").to_string();
            let cut = cleaned
                .rfind("</c:title>")
                .ok_or_else(|| invalid("title is not closed"))?;
            let patched = format!("{}{}{}", &cleaned[..cut], tx_pr, &cleaned[cut..]);
            format!(
                "{}{}{}",
                &chart[..found.start()],
                patched,
                &chart[found.end()..]
            )
        }
        None => {
            let block = format!(
                "<c:title><c:overlay val=\"0\"/><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Title</a:t></a:r></a:p></c:rich></c:tx><c:spPr><a:noFill/></c:spPr>{tx_pr}</c:title>"
            );
            let pos = chart
                .find("<c:plotArea")
                .ok_or_else(|| invalid("chart has no plotArea"))?;
            chart = chart.replacen(
                "<c:autoTitleDeleted val=\"1\"/>",
                "<c:autoTitleDeleted val=\"0\"/>",
                1,
            );
            format!("{}{}{}", &chart[..pos], block, &chart[pos..])
        }
    };
    chart = updated;
    let temp = path.with_extension("titlecolor.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the legend font color of one chart.
pub fn xlsx_set_chart_legend_color(path: &Path, name: &str, rgb: &str) -> std::io::Result<()> {
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "legend color must be 6 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let legend_re = Regex::new(r"(?s)<c:legend\b.*?</c:legend>").unwrap();
    let legend_block = legend_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid("chart has no legend block"))?;
    let txpr_re = Regex::new(r"(?s)<c:txPr\b.*?</c:txPr>").unwrap();
    let cleaned = txpr_re.replace_all(&legend_block, "").to_string();
    let tx_pr = format!(
        "<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>"
    );
    let cut = cleaned
        .rfind("</c:legend>")
        .ok_or_else(|| invalid("legend is not closed"))?;
    let updated = format!("{}{}{}", &cleaned[..cut], tx_pr, &cleaned[cut..]);
    chart = chart.replacen(&legend_block, &updated, 1);
    let temp = path.with_extension("legendcolor.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the outer border color of one chart area.
pub fn xlsx_set_chart_area_border(path: &Path, name: &str, rgb: &str) -> std::io::Result<()> {
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "border color must be 6 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let chart_close = chart
        .rfind("</c:chart>")
        .ok_or_else(|| invalid("chart part has no c:chart block"))?
        + "</c:chart>".len();
    let space_close = chart
        .rfind("</c:chartSpace>")
        .ok_or_else(|| invalid("chart part has no chartSpace"))?;
    if chart_close > space_close {
        return Err(invalid("chartSpace layout is unexpected"));
    }
    let tail = &chart[chart_close..space_close];
    let sp_re = Regex::new(r"(?s)<c:spPr\b.*?</c:spPr>").unwrap();
    let ln_tag = format!("<a:ln><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></a:ln>");
    let new_sp = format!("<c:spPr>{ln_tag}</c:spPr>");
    let updated_tail = match sp_re.find(tail) {
        Some(found) => format!(
            "{}{}{}",
            &tail[..found.start()],
            new_sp,
            &tail[found.end()..]
        ),
        None => format!("{tail}{new_sp}"),
    };
    chart = format!(
        "{}{}{}",
        &chart[..chart_close],
        updated_tail,
        &chart[space_close..]
    );
    let temp = path.with_extension("chartborder.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add fixed-value error bars to one chart series.
pub fn xlsx_set_chart_error_bars(
    path: &Path,
    name: &str,
    series: u32,
    amount: f64,
) -> std::io::Result<()> {
    if !amount.is_finite() || amount <= 0.0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "error bar amount must be a positive number",
        ));
    }
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let err_re = Regex::new(r"(?s)<c:errBars\b.*?</c:errBars>").unwrap();
    let cleaned = err_re.replace_all(&target, "").to_string();
    let value = trim_float(amount);
    let tag = format!(
        "<c:errBars><c:errDir val=\"y\"/><c:errBarType val=\"both\"/><c:errValType val=\"fixedVal\"/><c:val val=\"{value}\"/></c:errBars>"
    );
    let anchor = cleaned
        .find("<c:cat")
        .or_else(|| cleaned.find("</c:ser>"))
        .ok_or_else(|| invalid("series has no insertion point"))?;
    let updated = format!("{}{}{}", &cleaned[..anchor], tag, &cleaned[anchor..]);
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("errbars.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the plot-area border color of one chart.
pub fn xlsx_set_chart_plot_border(path: &Path, name: &str, rgb: &str) -> std::io::Result<()> {
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "border color must be 6 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let plot_re = Regex::new(r"(?s)<c:plotArea\b.*?</c:plotArea>").unwrap();
    let plot_block = plot_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid("chart has no plotArea block"))?;
    let sp_re = Regex::new(r"(?s)<c:spPr\b.*?</c:spPr>").unwrap();
    let ln_tag = format!("<a:ln><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></a:ln>");
    let updated = match sp_re.find(&plot_block) {
        Some(found) => {
            let sp = found.as_str();
            let ln_re = Regex::new(r"(?s)<a:ln\b[^>]*?(?:/>|>.*?</a:ln>)").unwrap();
            let cleaned = ln_re.replace_all(sp, "").to_string();
            let cut = cleaned
                .rfind("</c:spPr>")
                .ok_or_else(|| invalid("plotArea spPr is not closed"))?;
            let patched = format!("{}{}{}", &cleaned[..cut], ln_tag, &cleaned[cut..]);
            format!(
                "{}{}{}",
                &plot_block[..found.start()],
                patched,
                &plot_block[found.end()..]
            )
        }
        None => {
            let cut = plot_block
                .rfind("</c:plotArea>")
                .ok_or_else(|| invalid("plotArea is not closed"))?;
            format!(
                "{}<c:spPr>{ln_tag}</c:spPr>{}",
                &plot_block[..cut],
                &plot_block[cut..]
            )
        }
    };
    chart = chart.replacen(&plot_block, &updated, 1);
    let temp = path.with_extension("plotborder.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

pub fn xlsx_set_chart_data_label_color(
    path: &Path,
    name: &str,
    series: u32,
    rgb: &str,
) -> std::io::Result<()> {
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "label color must be 6 hex digits",
        ));
    }
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let dlbls_re = Regex::new(r"(?s)<c:dLbls\b.*?</c:dLbls>").unwrap();
    let txpr_re = Regex::new(r"(?s)<c:txPr\b.*?</c:txPr>").unwrap();
    let tx_pr = format!(
        "<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>"
    );
    let updated = match dlbls_re.find(&target) {
        Some(found) => {
            let block = found.as_str();
            let cleaned = txpr_re.replace_all(block, "").to_string();
            let cut = cleaned
                .rfind("</c:dLbls>")
                .ok_or_else(|| invalid("dLbls is not closed"))?;
            let updated_block = format!("{}{}{}", &cleaned[..cut], tx_pr, &cleaned[cut..]);
            format!(
                "{}{}{}",
                &target[..found.start()],
                updated_block,
                &target[found.end()..]
            )
        }
        None => {
            let anchor = target
                .find("<c:cat")
                .or_else(|| target.find("</c:ser>"))
                .ok_or_else(|| invalid("series has no insertion point"))?;
            format!(
                "{}<c:dLbls><c:showVal val=\"1\"/>{tx_pr}</c:dLbls>{}",
                &target[..anchor],
                &target[anchor..]
            )
        }
    };
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("dlabelcolor.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the data-label position for one chart series.
pub fn xlsx_set_chart_data_label_position(
    path: &Path,
    name: &str,
    series: u32,
    position: &str,
) -> std::io::Result<()> {
    let position = match position.trim().to_ascii_lowercase().as_str() {
        "center" => "ctr",
        "inside-end" | "inend" => "inEnd",
        "inside-base" | "inbase" => "inBase",
        "outside-end" | "outend" => "outEnd",
        "outside-base" | "outbase" => "outBase",
        "best-fit" | "bestfit" => "bestFit",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "label position must be center/inside-end/inside-base/outside-end/outside-base/best-fit",
            ))
        }
    };
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let dlbls_re = Regex::new(r"(?s)<c:dLbls\b.*?</c:dLbls>").unwrap();
    let pos_re = Regex::new(r#"<c:dLblPos\b[^>]*/>"#).unwrap();
    let pos_tag = format!("<c:dLblPos val=\"{position}\"/>");
    let updated = match dlbls_re.find(&target) {
        Some(found) => {
            let block = found.as_str();
            let cleaned = pos_re.replace_all(block, "").to_string();
            let open_end = cleaned
                .find('>')
                .map(|offset| offset + 1)
                .ok_or_else(|| invalid("dLbls tag is not closed"))?;
            let updated_block = format!(
                "{}{}{}",
                &cleaned[..open_end],
                pos_tag,
                &cleaned[open_end..]
            );
            format!(
                "{}{}{}",
                &target[..found.start()],
                updated_block,
                &target[found.end()..]
            )
        }
        None => {
            let anchor = target
                .find("<c:cat")
                .or_else(|| target.find("</c:ser>"))
                .ok_or_else(|| invalid("series has no insertion point"))?;
            format!(
                "{}<c:dLbls>{pos_tag}<c:showVal val=\"1\"/></c:dLbls>{}",
                &target[..anchor],
                &target[anchor..]
            )
        }
    };
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("dlabelpos.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the dash style of one axis' major gridlines.
pub fn xlsx_set_chart_gridline_dash(
    path: &Path,
    name: &str,
    axis: &str,
    dash: &str,
) -> std::io::Result<()> {
    let axis = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "cat" => "catAx",
        "y" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/y",
            ))
        }
    };
    let dash = match dash.trim().to_ascii_lowercase().as_str() {
        "solid" | "none" => "solid",
        "dash" => "dash",
        "dot" => "dot",
        "dashdot" | "dash-dot" => "dashDot",
        "longdash" | "long-dash" => "longDash",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "gridline dash must be solid/dash/dot/dashDot/longDash",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ax_re = Regex::new(&format!(r"(?s)<c:{axis}\b.*?</c:{axis}>")).unwrap();
    let ax_block = ax_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no {axis} block")))?;
    let grid_re =
        Regex::new(r"(?s)<c:majorGridlines\b[^>]*?(?:/>|>.*?</c:majorGridlines>)").unwrap();
    let dash_tag = format!("<a:prstDash val=\"{dash}\"/>");
    let dash_re = Regex::new(r#"<a:prstDash\b[^>]*/>"#).unwrap();
    let updated = match grid_re.find(&ax_block) {
        Some(found) => {
            let grid = found.as_str();
            let ln_re = Regex::new(r"(?s)<a:ln\b[^>]*?(?:/>|>.*?</a:ln>)").unwrap();
            match ln_re.find(grid) {
                Some(ln) => {
                    let body = ln.as_str();
                    let cleaned = dash_re.replace_all(body, "").to_string();
                    let cut = cleaned
                        .find("</a:ln>")
                        .or_else(|| cleaned.find("/>"))
                        .ok_or_else(|| invalid("a:ln is malformed"))?;
                    let mut patched = String::new();
                    patched.push_str(&cleaned[..cut]);
                    patched.push_str(&dash_tag);
                    patched.push_str(&cleaned[cut..]);
                    let patched_grid = format!(
                        "{}{}{}",
                        &grid[..ln.start()],
                        patched,
                        &grid[ln.end()..]
                    );
                    format!(
                        "{}{}{}",
                        &ax_block[..found.start()],
                        patched_grid,
                        &ax_block[found.end()..]
                    )
                }
                None => format!(
                    "{}<c:majorGridlines><c:spPr><a:ln>{dash_tag}</a:ln></c:spPr></c:majorGridlines>{}",
                    &ax_block[..found.start()],
                    &ax_block[found.end()..]
                ),
            }
        }
        None => {
            let anchor = ax_block
                .find("<c:majorTickMark")
                .or_else(|| ax_block.find("<c:minorTickMark"))
                .or_else(|| ax_block.find("<c:tickLblPos"))
                .or_else(|| ax_block.rfind("</c:catAx>"))
                .or_else(|| ax_block.rfind("</c:valAx>"))
                .unwrap_or(ax_block.len());
            format!(
                "{}<c:majorGridlines><c:spPr><a:ln>{dash_tag}</a:ln></c:spPr></c:majorGridlines>{}",
                &ax_block[..anchor],
                &ax_block[anchor..]
            )
        }
    };
    chart = chart.replacen(&ax_block, &updated, 1);
    let temp = path.with_extension("griddash.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the major-gridline color of one chart axis.
pub fn xlsx_set_chart_gridline_color(
    path: &Path,
    name: &str,
    axis: &str,
    rgb: &str,
) -> std::io::Result<()> {
    let axis = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "cat" => "catAx",
        "y" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/y",
            ))
        }
    };
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "gridline color must be 6 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ax_re = Regex::new(&format!(r"(?s)<c:{axis}\b.*?</c:{axis}>")).unwrap();
    let ax_block = ax_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no {axis} block")))?;
    let grid_re =
        Regex::new(r"(?s)<c:majorGridlines\b[^>]*?(?:/>|>.*?</c:majorGridlines>)").unwrap();
    let sp_pr = format!(
        "<c:spPr><a:ln><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></a:ln></c:spPr>"
    );
    let updated = match grid_re.find(&ax_block) {
        Some(found) => format!(
            "{}<c:majorGridlines>{sp_pr}</c:majorGridlines>{}",
            &ax_block[..found.start()],
            &ax_block[found.end()..]
        ),
        None => {
            let anchor = ax_block
                .find("<c:majorTickMark")
                .or_else(|| ax_block.find("<c:minorTickMark"))
                .or_else(|| ax_block.find("<c:tickLblPos"))
                .or_else(|| ax_block.rfind("</c:catAx>"))
                .or_else(|| ax_block.rfind("</c:valAx>"))
                .unwrap_or(ax_block.len());
            format!(
                "{}<c:majorGridlines>{sp_pr}</c:majorGridlines>{}",
                &ax_block[..anchor],
                &ax_block[anchor..]
            )
        }
    };
    chart = chart.replacen(&ax_block, &updated, 1);
    let temp = path.with_extension("gridcolor.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set where the value axis crosses the category axis, or vice versa.
pub fn xlsx_set_chart_axis_crosses(
    path: &Path,
    name: &str,
    axis: &str,
    value: &str,
) -> std::io::Result<()> {
    let axis = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "cat" => "catAx",
        "y" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/y",
            ))
        }
    };
    let value = match value.trim().to_ascii_lowercase().as_str() {
        "auto" | "autozero" => "autoZero",
        "min" | "minimum" => "min",
        "max" | "maximum" => "max",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "crosses must be autoZero/min/max",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ax_re = Regex::new(&format!(r"(?s)<c:{axis}\b.*?</c:{axis}>")).unwrap();
    let ax_block = ax_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no {axis} block")))?;
    let crosses_re = Regex::new(r#"<c:crosses\b[^>]*/>"#).unwrap();
    let cleaned = crosses_re.replace_all(&ax_block, "").to_string();
    let tag = format!("<c:crosses val=\"{value}\"/>");
    let anchor = cleaned
        .find("<c:majorTickMark")
        .or_else(|| cleaned.find("<c:minorTickMark"))
        .or_else(|| cleaned.find("<c:tickLblPos"))
        .or_else(|| cleaned.rfind("</c:catAx>"))
        .or_else(|| cleaned.rfind("</c:valAx>"))
        .unwrap_or(cleaned.len());
    let updated = format!("{}{}{}", &cleaned[..anchor], tag, &cleaned[anchor..]);
    chart = chart.replacen(&ax_block, &updated, 1);
    let temp = path.with_extension("axis-cross.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Toggle inverted (contrast) fill for negative values on one chart series.
pub fn xlsx_set_chart_invert_negative(
    path: &Path,
    name: &str,
    series: u32,
    invert: bool,
) -> std::io::Result<()> {
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let invert_re = Regex::new(r"<c:invertIfNegative\b[^>]*/>").unwrap();
    let cleaned = invert_re.replace_all(&target, "").to_string();
    let value = if invert { "1" } else { "0" };
    let tag = format!("<c:invertIfNegative val=\"{value}\"/>");
    let anchor = cleaned
        .find("<c:cat")
        .or_else(|| cleaned.find("</c:ser>"))
        .ok_or_else(|| invalid("series has no insertion point"))?;
    let updated = format!("{}{}{}", &cleaned[..anchor], tag, &cleaned[anchor..]);
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("invert.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the marker symbol of one chart series (circle/square/diamond/triangle/none).
pub fn xlsx_set_chart_marker(
    path: &Path,
    name: &str,
    series: u32,
    marker: &str,
) -> std::io::Result<()> {
    let symbol = match marker.trim().to_ascii_lowercase().as_str() {
        "circle" => "circle",
        "square" => "square",
        "diamond" => "diamond",
        "triangle" => "triangle",
        "none" => "none",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "marker must be circle, square, diamond, triangle, or none",
            ))
        }
    };
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let marker_re = Regex::new(r"(?s)<c:marker\b.*?</c:marker>").unwrap();
    let cleaned = marker_re.replace_all(&target, "").to_string();
    let updated = if symbol == "none" {
        cleaned
    } else {
        let tag = format!("<c:marker><c:symbol val=\"{symbol}\"/></c:marker>");
        let anchor = cleaned
            .find("<c:cat")
            .or_else(|| cleaned.find("</c:ser>"))
            .ok_or_else(|| invalid("series has no insertion point"))?;
        format!("{}{}{}", &cleaned[..anchor], tag, &cleaned[anchor..])
    };
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("marker.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set line width for one chart series (1..50 points).
pub fn xlsx_set_chart_line_width(path: &Path, name: &str, width_pt: u32) -> std::io::Result<()> {
    if !(1..=50).contains(&width_pt) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "line width must be 1-50 points",
        ));
    }
    let width = width_pt * 12_700;
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let line = format!(
        "<a:ln w=\"{width}\"><a:solidFill><a:srgbClr val=\"4472C4\"/></a:solidFill></a:ln>"
    );
    let ln_re = Regex::new(r"(?s)<a:ln\b[^>]*?(?:/>|>.*?</a:ln>)").unwrap();
    let sp_re = Regex::new(r"(?s)<c:spPr\b.*?</c:spPr>").unwrap();
    let mut output = String::with_capacity(chart.len());
    let mut last = 0;
    let mut found = 0;
    for capture in ser_re.find_iter(&chart) {
        let block = capture.as_str();
        output.push_str(&chart[last..capture.start()]);
        let updated = match sp_re.find(block) {
            Some(sp) => {
                let sp_block = sp.as_str();
                let cleaned = ln_re.replace_all(sp_block, "").to_string();
                let open_end = cleaned
                    .find('>')
                    .map(|offset| offset + 1)
                    .ok_or_else(|| invalid("spPr tag is not closed"))?;
                let updated_sp =
                    format!("{}{}{}", &cleaned[..open_end], line, &cleaned[open_end..]);
                format!(
                    "{}{}{}",
                    &block[..sp.start()],
                    updated_sp,
                    &block[sp.end()..]
                )
            }
            None => {
                let anchor = block
                    .find("</c:tx>")
                    .map(|pos| pos + "</c:tx>".len())
                    .or_else(|| block.find("<c:cat"))
                    .unwrap_or(0);
                format!(
                    "{}<c:spPr>{line}</c:spPr>{}",
                    &block[..anchor],
                    &block[anchor..]
                )
            }
        };
        output.push_str(&updated);
        last = capture.end();
        found += 1;
    }
    output.push_str(&chart[last..]);
    if found == 0 {
        return Err(invalid("chart has no series"));
    }
    chart = output;
    let temp = path.with_extension("linewidth.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Toggle smoothed lines on one line chart.
pub fn xlsx_set_chart_smooth(path: &Path, name: &str, smooth: bool) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    if !chart.contains("<c:lineChart>") && !chart.contains("<c:lineChart ") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart is not a line chart",
        ));
    }
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let value = if smooth { "1" } else { "0" };
    let smooth_tag = format!("<c:smooth val=\"{value}\"/>");
    let smooth_re = Regex::new(r#"<c:smooth\b[^>]*/>"#).unwrap();
    let mut output = String::with_capacity(chart.len());
    let mut last = 0;
    let mut found = 0;
    for capture in ser_re.find_iter(&chart) {
        let block = capture.as_str();
        output.push_str(&chart[last..capture.start()]);
        let updated = match smooth_re.find(block) {
            Some(tag) => format!(
                "{}{}{}",
                &block[..tag.start()],
                smooth_tag,
                &block[tag.end()..]
            ),
            None => {
                let anchor = block
                    .rfind("</c:ser>")
                    .ok_or_else(|| invalid("c:ser is not closed"))?;
                format!("{}{}{}", &block[..anchor], smooth_tag, &block[anchor..])
            }
        };
        output.push_str(&updated);
        last = capture.end();
        found += 1;
    }
    output.push_str(&chart[last..]);
    if found == 0 {
        return Err(invalid("chart has no series"));
    }
    chart = output;
    let temp = path.with_extension("smooth.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set bar direction for one chart: `col` (vertical) or `bar` (horizontal).
pub fn xlsx_set_chart_bar_direction(
    path: &Path,
    name: &str,
    direction: &str,
) -> std::io::Result<()> {
    let direction = match direction.trim().to_ascii_lowercase().as_str() {
        "col" | "column" | "vertical" => "col",
        "bar" | "horizontal" => "bar",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "bar direction must be col/vertical or bar/horizontal",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let bar_re = Regex::new(r"(?s)<c:barChart\b.*?</c:barChart>").unwrap();
    let bar_block = bar_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid("chart has no barChart block for direction"))?;
    let dir_re = Regex::new(r#"<c:barDir\b[^>]*/>"#).unwrap();
    let tag = format!("<c:barDir val=\"{direction}\"/>");
    let updated = match dir_re.find(&bar_block) {
        Some(found) => format!(
            "{}{}{}",
            &bar_block[..found.start()],
            tag,
            &bar_block[found.end()..]
        ),
        None => {
            let anchor = bar_block
                .find("<c:ser")
                .or_else(|| bar_block.find("</c:barChart>"))
                .ok_or_else(|| invalid("barChart has no insertion point"))?;
            format!("{}{}{}", &bar_block[..anchor], tag, &bar_block[anchor..])
        }
    };
    chart = chart.replacen(&bar_block, &updated, 1);
    let temp = path.with_extension("bardir.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the plot-area background color of one chart.
pub fn xlsx_set_chart_plot_area_color(path: &Path, name: &str, rgb: &str) -> std::io::Result<()> {
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    if !Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "plot area color must be 6 hex digits",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let plot_re = Regex::new(r"(?s)<c:plotArea\b.*?</c:plotArea>").unwrap();
    let plot_block = plot_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid("chart has no plotArea block"))?;
    let sp_re = Regex::new(r"(?s)<c:spPr\b.*?</c:spPr>").unwrap();
    let cleaned = sp_re.replace_all(&plot_block, "").to_string();
    let solid = format!("<c:spPr><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></c:spPr>");
    let position = cleaned
        .rfind("</c:plotArea>")
        .ok_or_else(|| invalid("plotArea is not closed"))?;
    let updated = format!("{}{}{}", &cleaned[..position], solid, &cleaned[position..]);
    chart = chart.replacen(&plot_block, &updated, 1);
    let temp = path.with_extension("plotcolor.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set bar gap width for one chart (0..500).
pub fn xlsx_set_chart_gap_width(path: &Path, name: &str, width: u32) -> std::io::Result<()> {
    if width > 500 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart gap width must be 0..500",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let bar_re = Regex::new(r"(?s)<c:barChart\b.*?</c:barChart>").unwrap();
    let bar_block = bar_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid("chart has no barChart block for gap width"))?;
    let gap_re = Regex::new(r#"<c:gapWidth\b[^>]*/>"#).unwrap();
    let tag = format!("<c:gapWidth val=\"{width}\"/>");
    let updated = match gap_re.find(&bar_block) {
        Some(found) => format!(
            "{}{}{}",
            &bar_block[..found.start()],
            tag,
            &bar_block[found.end()..]
        ),
        None => {
            let anchor = bar_block
                .find("<c:ser")
                .or_else(|| bar_block.find("<c:overlap"))
                .or_else(|| bar_block.find("</c:barChart>"))
                .ok_or_else(|| invalid("barChart has no insertion point"))?;
            format!("{}{}{}", &bar_block[..anchor], tag, &bar_block[anchor..])
        }
    };
    chart = chart.replacen(&bar_block, &updated, 1);
    let temp = path.with_extension("gapwidth.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set bar overlap for one chart (-100..100).
pub fn xlsx_set_chart_overlap(path: &Path, name: &str, overlap: i32) -> std::io::Result<()> {
    if !(-100..=100).contains(&overlap) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart overlap must be -100..100",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let bar_re = Regex::new(r"(?s)<c:barChart\b.*?</c:barChart>").unwrap();
    let bar_block = bar_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid("chart has no barChart block for overlap"))?;
    let overlap_re = Regex::new(r#"<c:overlap\b[^>]*/>"#).unwrap();
    let tag = format!("<c:overlap val=\"{overlap}\"/>");
    let updated = match overlap_re.find(&bar_block) {
        Some(found) => format!(
            "{}{}{}",
            &bar_block[..found.start()],
            tag,
            &bar_block[found.end()..]
        ),
        None => {
            let anchor = bar_block
                .find("<c:ser")
                .or_else(|| bar_block.find("</c:barChart>"))
                .ok_or_else(|| invalid("barChart has no insertion point"))?;
            format!("{}{}{}", &bar_block[..anchor], tag, &bar_block[anchor..])
        }
    };
    chart = chart.replacen(&bar_block, &updated, 1);
    let temp = path.with_extension("overlap.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Show or hide one chart axis (c:delete).
pub fn xlsx_set_chart_axis_visible(
    path: &Path,
    name: &str,
    axis: &str,
    visible: bool,
) -> std::io::Result<()> {
    let tag = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "category" | "cat" => "catAx",
        "y" | "value" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/category or y/value",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let axis_re = Regex::new(&format!("(?s)<c:{tag}\\b.*?</c:{tag}>")).unwrap();
    let axis_block = axis_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no c:{tag} block")))?;
    let value = if visible { "0" } else { "1" };
    let delete_re = Regex::new(r#"<c:delete\b[^>]*/>"#).unwrap();
    let tag_xml = format!("<c:delete val=\"{value}\"/>");
    let updated = match delete_re.find(&axis_block) {
        Some(found) => format!(
            "{}{}{}",
            &axis_block[..found.start()],
            tag_xml,
            &axis_block[found.end()..]
        ),
        None => {
            let anchor = if let Some(pos) = axis_block.find("<c:scaling") {
                let tail = &axis_block[pos..];
                tail.find("</c:scaling>")
                    .map(|offset| pos + offset + "</c:scaling>".len())
                    .unwrap_or(pos)
            } else if let Some(pos) = axis_block.find("<c:axId") {
                let tail = &axis_block[pos..];
                tail.find("/>")
                    .map(|offset| pos + offset + 2)
                    .unwrap_or(pos)
            } else {
                axis_block.find("</c:").unwrap_or_default()
            };
            format!(
                "{}{}{}",
                &axis_block[..anchor],
                tag_xml,
                &axis_block[anchor..]
            )
        }
    };
    chart = chart.replacen(&axis_block, &updated, 1);
    let temp = path.with_extension("axisvisible.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set tick label position on one chart axis (high, low, nextTo, none).
pub fn xlsx_set_chart_tick_labels(
    path: &Path,
    name: &str,
    axis: &str,
    position: &str,
) -> std::io::Result<()> {
    let position = match position.trim().to_ascii_lowercase().as_str() {
        "high" => "high",
        "low" => "low",
        "next-to" | "nextto" | "next_to" => "nextTo",
        "none" => "none",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "tick label position must be high, low, next-to, or none",
            ))
        }
    };
    let tag = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "category" | "cat" => "catAx",
        "y" | "value" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/category or y/value",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let axis_re = Regex::new(&format!("(?s)<c:{tag}\\b.*?</c:{tag}>")).unwrap();
    let axis_block = axis_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no c:{tag} block")))?;
    let tick_re = Regex::new(r#"<c:tickLblPos\b[^>]*/>"#).unwrap();
    let tag_xml = format!("<c:tickLblPos val=\"{position}\"/>");
    let updated = match tick_re.find(&axis_block) {
        Some(found) => format!(
            "{}{}{}",
            &axis_block[..found.start()],
            tag_xml,
            &axis_block[found.end()..]
        ),
        None => {
            let anchor = if let Some(pos) = axis_block.find("<c:tickMark") {
                pos
            } else if let Some(pos) = axis_block.find("<c:numFmt") {
                let tail = &axis_block[pos..];
                tail.find("/>")
                    .map(|offset| pos + offset + 2)
                    .unwrap_or(pos)
            } else if let Some(pos) = axis_block.find("<c:axPos") {
                let tail = &axis_block[pos..];
                tail.find("/>")
                    .map(|offset| pos + offset + 2)
                    .unwrap_or(pos)
            } else {
                axis_block.find("</c:").unwrap_or_default()
            };
            format!(
                "{}{}{}",
                &axis_block[..anchor],
                tag_xml,
                &axis_block[anchor..]
            )
        }
    };
    chart = chart.replacen(&axis_block, &updated, 1);
    let temp = path.with_extension("ticklabels.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Toggle major gridlines on one chart axis.
pub fn xlsx_set_chart_gridlines(
    path: &Path,
    name: &str,
    axis: &str,
    enabled: bool,
) -> std::io::Result<()> {
    let tag = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "category" | "cat" => "catAx",
        "y" | "value" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/category or y/value",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let axis_re = Regex::new(&format!("(?s)<c:{tag}\\b.*?</c:{tag}>")).unwrap();
    let axis_block = axis_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no c:{tag} block")))?;
    let grid_re =
        Regex::new(r"(?s)<c:majorGridlines\b[^>]*?(?:/>|>.*?</c:majorGridlines>)").unwrap();
    let cleaned = grid_re.replace_all(&axis_block, "").to_string();
    let updated = if enabled {
        let anchor = if let Some(pos) = cleaned.find("<c:axPos") {
            let tail = &cleaned[pos..];
            tail.find("/>")
                .map(|offset| pos + offset + 2)
                .unwrap_or(pos)
        } else {
            cleaned.find("</c:").unwrap_or_default()
        };
        format!(
            "{}<c:majorGridlines/>{}",
            &cleaned[..anchor],
            &cleaned[anchor..]
        )
    } else {
        cleaned
    };
    chart = chart.replacen(&axis_block, &updated, 1);
    let temp = path.with_extension("gridlines.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Rename one chart series (1-based index) with a literal name.
pub fn xlsx_set_chart_series_name(
    path: &Path,
    name: &str,
    series: u32,
    text: &str,
) -> std::io::Result<()> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series name must be 1-255 characters",
        ));
    }
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no series {series}")))?;
    let tx_re = Regex::new(r"(?s)<c:tx\b.*?</c:tx>").unwrap();
    let updated = match tx_re.find(&target) {
        Some(found) => format!(
            "{}<c:tx><c:v>{}</c:v></c:tx>{}",
            &target[..found.start()],
            xml_text(text),
            &target[found.end()..]
        ),
        None => format!(
            "{}<c:tx><c:v>{}</c:v></c:tx>{}",
            &target[..target.find("<c:cat").unwrap_or(target.len())],
            xml_text(text),
            &target[target.find("<c:cat").unwrap_or(target.len())..]
        ),
    };
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("seriesname.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Switch one embedded chart between bar and line families.
pub fn xlsx_set_chart_type(path: &Path, name: &str, kind: &str) -> std::io::Result<()> {
    let kind = kind.trim().to_ascii_lowercase();
    let (from, to, opening) = match kind.as_str() {
        "bar" => (
            "lineChart",
            "barChart",
            "<c:barDir val=\"col\"/><c:grouping val=\"clustered\"/>",
        ),
        "line" => ("barChart", "lineChart", "<c:grouping val=\"standard\"/>"),
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "chart kind must be bar or line",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let block_re = Regex::new(&format!("(?s)<c:{from}\\b.*?</c:{from}>"))
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let found = block_re
        .find(&chart)
        .map(|matched| matched.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no c:{from} block to switch")))?;
    let inner = found
        .strip_prefix("<c:")
        .and_then(|rest| rest.split_once('>'))
        .map(|(_, body)| body)
        .and_then(|body| body.strip_suffix(&format!("</c:{from}>")))
        .unwrap_or("");
    let body = if kind == "bar" {
        let cleaned = Regex::new(r"(?s)<c:grouping\b[^>]*/>").unwrap();
        let text = cleaned.replace_all(inner, "").to_string();
        format!("{opening}{text}")
    } else {
        let cleaned = Regex::new(r"(?s)<c:barDir\b[^>]*/>").unwrap();
        let cleaned2 = Regex::new(r"(?s)<c:grouping\b[^>]*/>").unwrap();
        let text = cleaned.replace_all(inner, "").to_string();
        let text = cleaned2.replace_all(&text, "").to_string();
        format!("{opening}{text}")
    };
    let updated = format!("<c:{to}>{body}</c:{to}>");
    chart = chart.replacen(&found, &updated, 1);
    let temp = path.with_extension("charttype.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set the solid fill color of one chart series (1-based index).
pub fn xlsx_set_chart_series_color(
    path: &Path,
    name: &str,
    series: u32,
    rgb: &str,
) -> std::io::Result<()> {
    let rgb = rgb.trim().trim_start_matches('#').to_ascii_uppercase();
    let valid = Regex::new(r"^[0-9A-F]{6}$").unwrap().is_match(&rgb);
    if !valid {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series color must be 6 hex digits",
        ));
    }
    if series == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "series index starts at 1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let target = ser_re
        .find_iter(&chart)
        .nth(series as usize - 1)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| {
            invalid(&format!(
                "chart has no series {series} (expected at least {series})"
            ))
        })?;
    let solid = format!("<c:spPr><a:solidFill><a:srgbClr val=\"{rgb}\"/></a:solidFill></c:spPr>");
    let sp_re = Regex::new(r"(?s)<c:spPr\b.*?</c:spPr>").unwrap();
    let updated = match sp_re.find(&target) {
        Some(found) => format!(
            "{}{}{}",
            &target[..found.start()],
            solid,
            &target[found.end()..]
        ),
        None => {
            let anchor = if let Some(pos) = target.find("</c:tx>") {
                pos + "</c:tx>".len()
            } else if let Some(pos) = target.find("<c:cat") {
                pos
            } else {
                target.find("</c:ser>").unwrap_or_default()
            };
            format!("{}{}{}", &target[..anchor], solid, &target[anchor..])
        }
    };
    chart = chart.replacen(&target, &updated, 1);
    let temp = path.with_extension("seriescolor.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Show or hide value data labels on one embedded chart.
pub fn xlsx_set_chart_data_labels(path: &Path, name: &str, enabled: bool) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let labels_re = Regex::new(r"(?s)<c:dLbls\b.*?</c:dLbls>").unwrap();
    let labels_self_re = Regex::new(r#"<c:dLbls\b[^>]*/>"#).unwrap();
    chart = labels_re.replace_all(&chart, "").to_string();
    chart = labels_self_re.replace_all(&chart, "").to_string();
    if enabled {
        let labels = "<c:dLbls><c:showVal val=\"1\"/></c:dLbls>";
        let anchor = chart
            .rfind("</c:ser>")
            .map(|pos| pos + "</c:ser>".len())
            .ok_or_else(|| invalid("chart has no c:ser closing tag"))?;
        chart.insert_str(anchor, labels);
    }
    let temp = path.with_extension("chartlabels.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set one embedded chart axis title.
pub fn xlsx_set_chart_axis_title(
    path: &Path,
    name: &str,
    axis: &str,
    title: &str,
) -> std::io::Result<()> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "axis title must be 1-255 characters",
        ));
    }
    let tag = match axis.trim().to_ascii_lowercase().as_str() {
        "x" | "category" | "cat" => "catAx",
        "y" | "value" | "val" => "valAx",
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "axis must be x/category or y/value",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let axis_re = Regex::new(&format!("(?s)<c:{tag}\\b.*?</c:{tag}>")).unwrap();
    let axis_block = axis_re
        .find(&chart)
        .map(|found| found.as_str().to_string())
        .ok_or_else(|| invalid(&format!("chart has no c:{tag} block")))?;
    let text = xml_attribute(title);
    let title_block = format!(
        "<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx></c:title>"
    );
    let axis_title_re = Regex::new(r"(?s)<c:title\b.*?</c:title>").unwrap();
    let updated = match axis_title_re.find(&axis_block) {
        Some(found) => format!(
            "{}{}{}",
            &axis_block[..found.start()],
            title_block,
            &axis_block[found.end()..]
        ),
        None => {
            let anchor = if let Some(pos) = axis_block.find("<c:axPos") {
                let tail = &axis_block[pos..];
                tail.find("/>")
                    .map(|offset| pos + offset + 2)
                    .unwrap_or(pos)
            } else if let Some(pos) = axis_block.find("<c:numFmt") {
                pos
            } else {
                axis_block
                    .find("</c:")
                    .ok_or_else(|| invalid("axis block has no insertion point"))?
            };
            format!(
                "{}{}{}",
                &axis_block[..anchor],
                title_block,
                &axis_block[anchor..]
            )
        }
    };
    chart = chart.replacen(&axis_block, &updated, 1);
    let temp = path.with_extension("axis title.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set one embedded chart legend position, or remove the legend.
pub fn xlsx_set_chart_legend(path: &Path, name: &str, position: &str) -> std::io::Result<()> {
    let position = position.trim().to_ascii_lowercase();
    let code = match position.as_str() {
        "right" => Some("r"),
        "left" => Some("l"),
        "bottom" => Some("b"),
        "top" => Some("t"),
        "top-right" => Some("tr"),
        "none" => None,
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "legend position must be right, left, bottom, top, top-right, or none",
            ))
        }
    };
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let mut index = 0usize;
    let mut matched = None;
    for capture in anchor_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<c:chart") {
            continue;
        }
        index += 1;
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            matched = Some(index);
            break;
        }
    }
    let index = matched.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        )
    })?;
    let part = format!("xl/charts/chart{index}.xml");
    let mut chart = read_entry(&mut archive, &part).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("chart part {part} is missing"),
        )
    })?;
    let legend_re = Regex::new(r"(?s)<c:legend\b.*?</c:legend>").unwrap();
    let legend_self_re = Regex::new(r#"<c:legend\b[^>]*/>"#).unwrap();
    chart = legend_re.replace_all(&chart, "").to_string();
    chart = legend_self_re.replace_all(&chart, "").to_string();
    if let Some(code) = code {
        let legend =
            format!("<c:legend><c:legendPos val=\"{code}\"/><c:overlay val=\"0\"/></c:legend>");
        let anchor = match chart.find("</c:plotArea>") {
            Some(pos) => pos + "</c:plotArea>".len(),
            None => chart
                .find("</c:chart>")
                .ok_or_else(|| invalid("chart part has no c:chart closing tag"))?,
        };
        chart.insert_str(anchor, &legend);
    }
    let temp = path.with_extension("chartlegend.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for archive_index in 0..archive.len() {
        let mut entry = archive.by_index(archive_index)?;
        let entry_name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if entry_name == part {
            chart.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&entry_name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Resize one embedded chart, in pixels (1 px = 9525 EMU).
pub fn xlsx_resize_chart(
    path: &Path,
    name: &str,
    width_px: u32,
    height_px: u32,
) -> std::io::Result<()> {
    if !(1..=10_000).contains(&width_px) || !(1..=10_000).contains(&height_px) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart size must be 1-10000 pixels",
        ));
    }
    let width = width_px * 9525;
    let height = height_px * 9525;
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let ext_re = Regex::new(r#"<a:ext\b[^>]*/>"#).unwrap();
    let col_re = Regex::new(r"<xdr:col>\d+</xdr:col>").unwrap();
    let row_re = Regex::new(r"<xdr:row>\d+</xdr:row>").unwrap();
    let mut resized = false;
    let mut output = String::with_capacity(drawing.len());
    let mut last = 0;
    for capture in anchor_re.find_iter(&drawing) {
        output.push_str(&drawing[last..capture.start()]);
        let block = capture.as_str();
        let matches = block.contains("<c:chart")
            && block
                .find("<xdr:cNvPr ")
                .and_then(|pos| {
                    let tail = &block[pos..];
                    let end = tail.find('>')?;
                    tag_attribute(&tail[..=end], "name")
                })
                .is_some_and(|value| value.eq_ignore_ascii_case(name.trim()));
        if matches {
            let from_start = block.find("<xdr:from>").unwrap_or(0);
            let from_end = block
                .find("</xdr:from>")
                .map(|pos| pos + "</xdr:from>".len())
                .unwrap_or(block.len());
            let to_start = block.find("<xdr:to>").unwrap_or(block.len());
            let to_end = block
                .find("</xdr:to>")
                .map(|pos| pos + "</xdr:to>".len())
                .unwrap_or(block.len());
            let from_block = &block[from_start..from_end];
            let old_col = col_re
                .find(from_block)
                .and_then(|m| {
                    m.as_str()
                        .replace("<xdr:col>", "")
                        .replace("</xdr:col>", "")
                        .parse::<u32>()
                        .ok()
                })
                .unwrap_or(0);
            let old_row = row_re
                .find(from_block)
                .and_then(|m| {
                    m.as_str()
                        .replace("<xdr:row>", "")
                        .replace("</xdr:row>", "")
                        .parse::<u32>()
                        .ok()
                })
                .unwrap_or(0);
            let to_col = old_col + width_px.div_ceil(64);
            let to_row = old_row + height_px.div_ceil(20);
            let new_to = format!(
                "<xdr:to><xdr:col>{to_col}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{to_row}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to>",
            );
            let mut swapped = String::with_capacity(block.len());
            swapped.push_str(&block[..to_start]);
            swapped.push_str(&new_to);
            swapped.push_str(&block[to_end..]);
            if let Some(found) = ext_re.find(&swapped) {
                let tag = found.as_str();
                let opening = tag.trim_end_matches("/>").trim_end();
                let with_width = replace_attribute(opening, "cx", &width.to_string());
                let updated = format!(
                    "{}/>",
                    replace_attribute(&with_width, "cy", &height.to_string())
                );
                let start = found.start();
                let end = found.end();
                swapped.replace_range(start..end, &updated);
                output.push_str(&swapped);
                resized = true;
                last = capture.end();
                continue;
            }
        }
        output.push_str(block);
        last = capture.end();
    }
    output.push_str(&drawing[last..]);
    if !resized {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?} with an extent"),
        ));
    }
    drawing = output;
    let temp = path.with_extension("chartresize.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/drawings/drawing1.xml" {
            drawing.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Resize one embedded picture, in pixels (1 px = 9525 EMU).
pub fn xlsx_resize_image(
    path: &Path,
    name: &str,
    width_px: u32,
    height_px: u32,
) -> std::io::Result<()> {
    if !(1..=10_000).contains(&width_px) || !(1..=10_000).contains(&height_px) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "image size must be 1-10000 pixels",
        ));
    }
    let width = width_px * 9525;
    let height = height_px * 9525;
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let block_re = Regex::new(
        r"(?s)<xdr:(?:oneCellAnchor|twoCellAnchor)\b.*?</xdr:(?:oneCellAnchor|twoCellAnchor)>",
    )
    .unwrap();
    let ext_re = Regex::new(r#"<xdr:ext\b[^>]*/>"#).unwrap();
    let mut resized = false;
    let mut output = String::with_capacity(drawing.len());
    let mut last = 0;
    for capture in block_re.find_iter(&drawing) {
        output.push_str(&drawing[last..capture.start()]);
        let block = capture.as_str();
        let matches = block.contains("<xdr:pic")
            && block
                .find("<xdr:cNvPr ")
                .and_then(|pos| {
                    let tail = &block[pos..];
                    let end = tail.find('>')?;
                    tag_attribute(&tail[..=end], "name")
                })
                .is_some_and(|value| value.eq_ignore_ascii_case(name.trim()));
        if matches {
            if let Some(found) = ext_re.find(block) {
                let tag = found.as_str();
                let opening = tag.trim_end_matches("/>").trim_end();
                let with_width = replace_attribute(opening, "cx", &width.to_string());
                let updated = format!(
                    "{}/>",
                    replace_attribute(&with_width, "cy", &height.to_string())
                );
                let start = found.start();
                let end = found.end();
                output.push_str(&block[..start]);
                output.push_str(&updated);
                output.push_str(&block[end..]);
                resized = true;
                last = capture.end();
                continue;
            }
        }
        output.push_str(block);
        last = capture.end();
    }
    output.push_str(&drawing[last..]);
    if !resized {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no picture named {name:?} with an extent"),
        ));
    }
    drawing = output;
    let temp = path.with_extension("imageresize.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/drawings/drawing1.xml" {
            drawing.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Move one embedded chart (with its size) to a new top-left anchor cell.
pub fn xlsx_move_chart(path: &Path, name: &str, anchor: &str) -> std::io::Result<()> {
    let anchor = anchor.trim().to_ascii_uppercase();
    let letters: String = anchor
        .chars()
        .take_while(|ch| ch.is_ascii_alphabetic())
        .collect();
    let digits: String = anchor.chars().skip(letters.len()).collect();
    let column = column_letters_to_number(&letters);
    let row: u32 = digits.parse().unwrap_or(0);
    if column == 0 || row == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "chart anchor must be a cell reference like A1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:twoCellAnchor\b.*?</xdr:twoCellAnchor>").unwrap();
    let col_re = Regex::new(r"<xdr:col>\d+</xdr:col>").unwrap();
    let row_re = Regex::new(r"<xdr:row>\d+</xdr:row>").unwrap();
    let mut moved = false;
    let mut output = String::with_capacity(drawing.len());
    let mut last = 0;
    for capture in anchor_re.find_iter(&drawing) {
        output.push_str(&drawing[last..capture.start()]);
        let block = capture.as_str();
        let has_chart = block.contains("<c:chart");
        let matches = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .is_some_and(|value| value.eq_ignore_ascii_case(name.trim()));
        if matches && has_chart {
            let from_start = block.find("<xdr:from>").unwrap_or(0);
            let from_end = block
                .find("</xdr:from>")
                .map(|pos| pos + "</xdr:from>".len())
                .unwrap_or(block.len());
            let to_start = block.find("<xdr:to>").unwrap_or(block.len());
            let to_end = block
                .find("</xdr:to>")
                .map(|pos| pos + "</xdr:to>".len())
                .unwrap_or(block.len());
            let from_block = &block[from_start..from_end];
            let to_block = &block[to_start..to_end];
            let old_col = col_re
                .find(from_block)
                .and_then(|m| {
                    m.as_str()
                        .replace("<xdr:col>", "")
                        .replace("</xdr:col>", "")
                        .parse::<u32>()
                        .ok()
                })
                .unwrap_or(0);
            let old_row = row_re
                .find(from_block)
                .and_then(|m| {
                    m.as_str()
                        .replace("<xdr:row>", "")
                        .replace("</xdr:row>", "")
                        .parse::<u32>()
                        .ok()
                })
                .unwrap_or(0);
            let new_col = column - 1;
            let new_row = row - 1;
            let d_col = new_col as i64 - old_col as i64;
            let d_row = new_row as i64 - old_row as i64;
            let old_to_col = col_re
                .find(to_block)
                .and_then(|m| {
                    m.as_str()
                        .replace("<xdr:col>", "")
                        .replace("</xdr:col>", "")
                        .parse::<u32>()
                        .ok()
                })
                .unwrap_or(new_col);
            let old_to_row = row_re
                .find(to_block)
                .and_then(|m| {
                    m.as_str()
                        .replace("<xdr:row>", "")
                        .replace("</xdr:row>", "")
                        .parse::<u32>()
                        .ok()
                })
                .unwrap_or(new_row);
            let to_col = (old_to_col as i64 + d_col).max(new_col as i64) as u32;
            let to_row = (old_to_row as i64 + d_row).max(new_row as i64) as u32;
            let new_from = format!(
                "<xdr:from><xdr:col>{new_col}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{new_row}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from>",
            );
            let new_to = format!(
                "<xdr:to><xdr:col>{to_col}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{to_row}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to>",
            );
            output.push_str(&block[..from_start]);
            output.push_str(&new_from);
            output.push_str(&block[from_end..to_start]);
            output.push_str(&new_to);
            output.push_str(&block[to_end..]);
            moved = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    output.push_str(&drawing[last..]);
    if !moved {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        ));
    }
    drawing = output;
    let temp = path.with_extension("chartmove.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/drawings/drawing1.xml" {
            drawing.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Move one embedded picture to a new top-left anchor cell.
pub fn xlsx_move_image(path: &Path, name: &str, anchor: &str) -> std::io::Result<()> {
    let anchor = anchor.trim().to_ascii_uppercase();
    let letters: String = anchor
        .chars()
        .take_while(|ch| ch.is_ascii_alphabetic())
        .collect();
    let digits: String = anchor.chars().skip(letters.len()).collect();
    let column = column_letters_to_number(&letters);
    let row: u32 = digits.parse().unwrap_or(0);
    if column == 0 || row == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "image anchor must be a cell reference like A1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(r"(?s)<xdr:oneCellAnchor\b.*?</xdr:oneCellAnchor>").unwrap();
    let col_re = Regex::new(r"<xdr:col>\d+</xdr:col>").unwrap();
    let row_re = Regex::new(r"<xdr:row>\d+</xdr:row>").unwrap();
    let mut moved = false;
    let mut output = String::with_capacity(drawing.len());
    let mut last = 0;
    for capture in anchor_re.find_iter(&drawing) {
        output.push_str(&drawing[last..capture.start()]);
        let block = capture.as_str();
        let matches = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .is_some_and(|value| value.eq_ignore_ascii_case(name.trim()));
        if matches {
            let from_start = block.find("<xdr:from>").unwrap_or(0);
            let from_end = block.find("</xdr:from>").unwrap_or(block.len());
            let from_block = &block[from_start..from_end];
            let new_col = format!("<xdr:col>{}</xdr:col>", column - 1);
            let new_row = format!("<xdr:row>{}</xdr:row>", row - 1);
            let with_col = col_re.replacen(from_block, 1, new_col.as_str());
            let new_from = row_re.replacen(with_col.as_ref(), 1, new_row.as_str());
            output.push_str(&block[..from_start]);
            output.push_str(&new_from);
            output.push_str(&block[from_end..]);
            moved = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    output.push_str(&drawing[last..]);
    if !moved {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no picture named {name:?}"),
        ));
    }
    drawing = output;
    let temp = path.with_extension("imgmove.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/drawings/drawing1.xml" {
            drawing.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove one embedded chart (matched by drawing name) from the first worksheet.
pub fn xlsx_remove_chart(path: &Path, name: &str) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let frame_re = Regex::new(r"(?s)<xdr:graphicFrame\b.*?</xdr:graphicFrame>").unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(drawing.len());
    let mut last = 0;
    for capture in frame_re.find_iter(&drawing) {
        output.push_str(&drawing[last..capture.start()]);
        let block = capture.as_str();
        let matches = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .is_some_and(|value| value.eq_ignore_ascii_case(name.trim()));
        if matches {
            removed = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    output.push_str(&drawing[last..]);
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no chart named {name:?}"),
        ));
    }
    drawing = output;
    let temp = path.with_extension("chartremove.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/drawings/drawing1.xml" {
            drawing.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove one embedded picture (matched by drawing name) from the first worksheet.
pub fn xlsx_remove_image(path: &Path, name: &str) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let anchor_re = Regex::new(
        r"(?s)<xdr:(?:oneCellAnchor|twoCellAnchor)\b.*?</xdr:(?:oneCellAnchor|twoCellAnchor)>",
    )
    .unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(drawing.len());
    let mut last = 0;
    for capture in anchor_re.find_iter(&drawing) {
        output.push_str(&drawing[last..capture.start()]);
        let block = capture.as_str();
        let matches = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .is_some_and(|value| value.eq_ignore_ascii_case(name.trim()));
        if matches {
            removed = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    output.push_str(&drawing[last..]);
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no picture named {name:?}"),
        ));
    }
    drawing = output;
    let temp = path.with_extension("imgremove.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/drawings/drawing1.xml" {
            drawing.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Add one minimal pivot table over a new output range.
///
/// Writes a pivot cache definition, an empty cache record set, the pivot table definition and
/// the required relationships/content types. Refuses workbooks that already contain pivots.
pub fn xlsx_add_pivot_table(
    path: &Path,
    name: &str,
    range: &str,
    source_range: &str,
    row_field: &str,
    data_field: &str,
) -> std::io::Result<()> {
    if name.trim().is_empty() || row_field.trim().is_empty() || data_field.trim().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "pivot name, row field and data field must not be empty",
        ));
    }
    if !range.contains(':') || !source_range.contains(':') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "pivot range and source range must look like A1:C5",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|entry| entry.name().to_string())
        })
        .collect();
    if names.iter().any(|name| name.starts_with("xl/pivotCache/"))
        || names.iter().any(|name| name.starts_with("xl/pivotTables/"))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook already contains pivot parts",
        ));
    }
    let mut workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let mut workbook_rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels")?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut sheet_rels = read_entry(&mut archive, "xl/worksheets/_rels/sheet1.xml.rels")
        .unwrap_or_else(|_| "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".to_string());
    let mut content_types = read_entry(&mut archive, "[Content_Types].xml")?;
    let cache_definition = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<pivotCacheDefinition xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" r:id=\"rIdPivotRecords\" refreshOnLoad=\"1\"><cacheSource type=\"worksheet\"><worksheetSource ref=\"{}\"/></cacheSource><cacheFields count=\"2\"><cacheField name=\"{}\"><sharedItems/></cacheField><cacheField name=\"{}\"/></cacheFields></pivotCacheDefinition>",
        xml_attribute(source_range),
        xml_attribute(row_field),
        xml_attribute(data_field)
    );
    let cache_definition_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdPivotRecords\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheRecords\" Target=\"pivotCacheRecords1.xml\"/></Relationships>".to_string();
    let cache_records = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<pivotCacheRecords xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" count=\"0\"/>".to_string();
    let pivot_definition = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<pivotTableDefinition xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" name=\"{}\" cacheId=\"1\" dataCaption=\"Values\"><location ref=\"{}\" firstHeaderRow=\"1\" firstDataRow=\"1\" firstDataCol=\"1\"/><pivotFields count=\"2\"><pivotField axis=\"axisRow\" showAll=\"0\"><items count=\"0\"/></pivotField><pivotField dataField=\"1\" showAll=\"0\"/></pivotFields><rowFields count=\"1\"><field x=\"0\"/></rowFields><rowItems count=\"0\"/><colFields count=\"0\"/><dataFields count=\"1\"><dataField name=\"{}\" fld=\"1\" subtotal=\"sum\"/></dataFields><pivotTableStyleInfo showRowHeaders=\"1\" showColHeaders=\"1\" showRowStripes=\"0\" showColStripes=\"0\" showLastColumn=\"1\"/></pivotTableDefinition>",
        xml_attribute(name),
        xml_attribute(range),
        xml_attribute(data_field)
    );
    if !workbook.contains("xmlns:r=") {
        workbook = workbook.replacen(
            "<workbook ",
            "<workbook xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    workbook = workbook.replacen(
        "</sheets>",
        "</sheets><pivotCaches><pivotCache cacheId=\"1\" r:id=\"rIdPivotCache1\"/></pivotCaches>",
        1,
    );
    workbook_rels = workbook_rels.replacen(
        "</Relationships>",
        "<Relationship Id=\"rIdPivotCache1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheDefinition\" Target=\"pivotCache/pivotCacheDefinition1.xml\"/></Relationships>",
        1,
    );
    if !sheet_xml.contains("xmlns:r=") {
        sheet_xml = sheet_xml.replacen(
            "<worksheet ",
            "<worksheet xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" ",
            1,
        );
    }
    sheet_xml = sheet_xml.replacen(
        "</worksheet>",
        "<pivotTableParts count=\"1\"><pivotTablePart r:id=\"rIdPivotTable1\"/></pivotTableParts></worksheet>",
        1,
    );
    sheet_rels = sheet_rels.replacen(
        "</Relationships>",
        "<Relationship Id=\"rIdPivotTable1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable\" Target=\"../pivotTables/pivotTable1.xml\"/></Relationships>",
        1,
    );
    for (part, kind) in [
        (
            "/xl/pivotTables/pivotTable1.xml",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotTable+xml",
        ),
        (
            "/xl/pivotCache/pivotCacheDefinition1.xml",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml",
        ),
        (
            "/xl/pivotCache/pivotCacheRecords1.xml",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheRecords+xml",
        ),
    ] {
        content_types = content_types.replacen(
            "</Types>",
            &format!("<Override PartName=\"{part}\" ContentType=\"{kind}\"/></Types>"),
            1,
        );
    }
    let temp = path.with_extension("pivot.tmp");
    let target = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut had_sheet_rels = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let output = if name == "xl/workbook.xml" {
            workbook.as_bytes().to_vec()
        } else if name == "xl/_rels/workbook.xml.rels" {
            workbook_rels.as_bytes().to_vec()
        } else if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else if name == "xl/worksheets/_rels/sheet1.xml.rels" {
            had_sheet_rels = true;
            sheet_rels.as_bytes().to_vec()
        } else if name == "[Content_Types].xml" {
            content_types.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &output)?;
    }
    for (part, body) in [
        ("xl/pivotTables/pivotTable1.xml", pivot_definition),
        ("xl/pivotCache/pivotCacheDefinition1.xml", cache_definition),
        (
            "xl/pivotCache/_rels/pivotCacheDefinition1.xml.rels",
            cache_definition_rels,
        ),
        ("xl/pivotCache/pivotCacheRecords1.xml", cache_records),
    ] {
        writer
            .start_file(part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, body.as_bytes())?;
    }
    if !had_sheet_rels {
        writer
            .start_file("xl/worksheets/_rels/sheet1.xml.rels", options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, sheet_rels.as_bytes())?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// One pivot cache referenced from the workbook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PivotCacheInfo {
    pub cache_id: u32,
    /// Source worksheet range such as `A1:B3`.
    pub source_range: String,
    /// Cache field names in declaration order.
    pub fields: Vec<String>,
    /// Record count declared by the cache record part.
    pub record_count: u32,
}

/// Read pivot cache definitions attached to the workbook.
pub fn xlsx_pivot_caches(input: &Path) -> std::io::Result<Vec<PivotCacheInfo>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let Some(start) = workbook.find("<pivotCaches") else {
        return Ok(Vec::new());
    };
    let tail = &workbook[start..];
    let cache_re = Regex::new(r#"<pivotCache\b[^>]*/>"#).unwrap();
    let mut caches = Vec::new();
    for capture in cache_re.find_iter(tail) {
        let tag = capture.as_str();
        let cache_id = tag_attribute(tag, "cacheId")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0);
        let Some(rid) = tag_attribute(tag, "r:id") else {
            continue;
        };
        let Some(definition_target) = relationship_target(&rels, &rid) else {
            continue;
        };
        let definition_path = definition_target
            .strip_prefix('/')
            .map(str::to_string)
            .unwrap_or_else(|| format!("xl/{}", definition_target.trim_start_matches("./")));
        let definition = match read_entry(&mut archive, &definition_path) {
            Ok(xml) => xml,
            Err(_) => continue,
        };
        let source_range = definition
            .find("<worksheetSource ")
            .map(|pos| &definition[pos..])
            .and_then(|tail| {
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "ref")
            })
            .unwrap_or_default();
        let mut fields = Vec::new();
        let mut rest = &definition[..];
        while let Some(pos) = rest.find("<cacheField ") {
            let field_tail = &rest[pos..];
            let Some(close) = field_tail.find('>') else {
                break;
            };
            if let Some(name) = tag_attribute(&field_tail[..=close], "name") {
                fields.push(name);
            }
            rest = &field_tail[close + 1..];
        }
        let directory = definition_path
            .rsplit_once('/')
            .map(|(dir, _)| dir.to_string())
            .unwrap_or_default();
        let file_name = definition_path.rsplit('/').next().unwrap_or("");
        let definition_rels =
            read_entry(&mut archive, &format!("{directory}/_rels/{file_name}.rels"))
                .unwrap_or_default();
        let mut record_count = 0;
        if let Some(records_target) = relationships_of_type(&definition_rels, "/pivotCacheRecords")
            .into_iter()
            .next()
        {
            let records_path = resolve_part(&directory, &records_target);
            if let Ok(records) = read_entry(&mut archive, &records_path) {
                let open = records.find("<pivotCacheRecords").unwrap_or(0);
                let end = records[open..].find('>').unwrap_or(0);
                record_count = tag_attribute(&records[open..=open + end], "count")
                    .and_then(|value| value.parse::<u32>().ok())
                    .unwrap_or(0);
            }
        }
        caches.push(PivotCacheInfo {
            cache_id,
            source_range,
            fields,
            record_count,
        });
    }
    Ok(caches)
}

/// One pivot table referenced from a worksheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PivotInfo {
    pub sheet: String,
    pub name: String,
    pub cache_id: u32,
    /// Pivot output range such as `A1:C5`.
    pub range: String,
}

/// Read pivot tables attached to one worksheet (or all worksheets).
pub fn xlsx_pivot_tables(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<PivotInfo>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected: Vec<&SheetRef> = if sheet.is_some() {
        vec![select_sheet(&sheets, sheet)?]
    } else {
        sheets.iter().collect()
    };
    let mut pivots = Vec::new();
    for current in &selected {
        let target = relationship_target(&rels, &current.rid)
            .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
            .ok_or_else(|| invalid("xlsx sheet has no relationship target"))?;
        let normalized = if let Some(stripped) = target.strip_prefix('/') {
            stripped.to_string()
        } else if target.starts_with("xl/") {
            target
        } else {
            format!("xl/{}", target.trim_start_matches("./"))
        };
        let directory = normalized
            .rsplit_once('/')
            .map(|(dir, _)| dir.to_string())
            .unwrap_or_default();
        let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
        let sheet_rels = read_entry(&mut archive, &format!("{directory}/_rels/{file_name}.rels"))
            .unwrap_or_default();
        for pivot_target in relationships_of_type(&sheet_rels, "/pivotTable") {
            let pivot_path = resolve_part(&directory, &pivot_target);
            let xml = match read_entry(&mut archive, &pivot_path) {
                Ok(xml) => xml,
                Err(_) => continue,
            };
            let Some(open) = xml.find("<pivotTableDefinition ") else {
                continue;
            };
            let tail = &xml[open..];
            let Some(tag_end) = tail.find('>') else {
                continue;
            };
            let tag = &tail[..=tag_end];
            let name = tag_attribute(tag, "name").unwrap_or_default();
            let cache_id = tag_attribute(tag, "cacheId")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0);
            let mut rest = &tail[tag_end..];
            let mut range = String::new();
            if let Some(pos) = rest.find("<location ") {
                let location_tail = &rest[pos..];
                if let Some(location_end) = location_tail.find('>') {
                    range =
                        tag_attribute(&location_tail[..=location_end], "ref").unwrap_or_default();
                }
            }
            let _ = &mut rest;
            pivots.push(PivotInfo {
                sheet: current.name.clone(),
                name,
                cache_id,
                range,
            });
        }
    }
    Ok(pivots)
}

/// Clear every value in `docProps/core.xml`, keeping the part itself.
pub fn xlsx_clear_core_properties(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut core = read_entry(&mut archive, "docProps/core.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no docProps/core.xml",
        )
    })?;
    let start = core.find("<cp:coreProperties").ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "docProps/core.xml has no coreProperties root",
        )
    })?;
    let open_end = core[start..]
        .find('>')
        .map(|offset| start + offset + 1)
        .ok_or_else(|| invalid("malformed coreProperties tag"))?;
    core = format!("{}</cp:coreProperties>", &core[..open_end]);
    let temp = path.with_extension("coreclear.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "docProps/core.xml" {
            core.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Replace the binary payload of one embedded picture with `source`.
pub fn xlsx_replace_image(path: &Path, name: &str, source: &Path) -> std::io::Result<()> {
    let payload = std::fs::read(source)?;
    if payload.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "replacement image is empty",
        ));
    }
    let extension = source
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "replacement image must be png, jpg, jpeg or gif",
        ));
    }
    let file = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let rels = read_entry(&mut archive, "xl/drawings/_rels/drawing1.xml.rels").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "drawing has no relationships part",
        )
    })?;
    let block_re = Regex::new(
        r"(?s)<xdr:(?:oneCellAnchor|twoCellAnchor)\b.*?</xdr:(?:oneCellAnchor|twoCellAnchor)>",
    )
    .unwrap();
    let mut rid = None;
    for capture in block_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<xdr:pic") {
            continue;
        }
        let found = block
            .find("<xdr:cNvPr ")
            .and_then(|pos| {
                let tail = &block[pos..];
                let end = tail.find('>')?;
                tag_attribute(&tail[..=end], "name")
            })
            .unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            rid = block.find("r:embed=\"").and_then(|pos| {
                let tail = &block[pos + "r:embed=\"".len()..];
                let end = tail.find('"')?;
                Some(tail[..end].to_string())
            });
            break;
        }
    }
    let rid = rid.ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no picture named {name:?}"),
        )
    })?;
    let target = relationship_target(&rels, &rid).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("picture relationship {rid:?} has no target"),
        )
    })?;
    let media = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target.clone()
    } else {
        format!(
            "xl/{}",
            target.trim_start_matches("./").trim_start_matches("../")
        )
    };
    let media_extension = std::path::Path::new(&media)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_default();
    if extension != media_extension && !(extension == "jpg" && media_extension == "jpeg") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("replacement must use the same format as {media} ({media_extension})"),
        ));
    }
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path)?).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let temp = path.with_extension("image.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    let mut replaced = false;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let data = if part == media {
            replaced = true;
            payload.clone()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &data)?;
    }
    if !replaced {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("media part {media} is missing"),
        ));
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read the alternative text (`descr`) of one embedded picture.
pub fn xlsx_image_alt_text(input: &Path, name: &str) -> std::io::Result<Option<String>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let block_re = Regex::new(
        r"(?s)<xdr:(?:oneCellAnchor|twoCellAnchor)\b.*?</xdr:(?:oneCellAnchor|twoCellAnchor)>",
    )
    .unwrap();
    let mut alt = None;
    for capture in block_re.find_iter(&drawing) {
        let block = capture.as_str();
        if !block.contains("<xdr:pic") {
            continue;
        }
        let Some(pos) = block.find("<xdr:cNvPr ") else {
            continue;
        };
        let tail = &block[pos..];
        let Some(end) = tail.find('>') else {
            continue;
        };
        let tag = &tail[..=end];
        let found = tag_attribute(tag, "name").unwrap_or_default();
        if found.eq_ignore_ascii_case(name.trim()) {
            alt = tag_attribute(tag, "descr");
        }
    }
    Ok(alt)
}

/// Set the alternative text (`descr`) of one embedded picture.
pub fn xlsx_set_image_alt_text(path: &Path, name: &str, text: &str) -> std::io::Result<()> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "image alt text must be 1-255 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no drawing part",
        )
    })?;
    let block_re = Regex::new(
        r"(?s)<xdr:(?:oneCellAnchor|twoCellAnchor)\b.*?</xdr:(?:oneCellAnchor|twoCellAnchor)>",
    )
    .unwrap();
    let mut updated = false;
    let mut output = String::with_capacity(drawing.len());
    let mut last = 0;
    for capture in block_re.find_iter(&drawing) {
        output.push_str(&drawing[last..capture.start()]);
        let block = capture.as_str();
        let matches = block.contains("<xdr:pic")
            && block
                .find("<xdr:cNvPr ")
                .and_then(|pos| {
                    let tail = &block[pos..];
                    let end = tail.find('>')?;
                    tag_attribute(&tail[..=end], "name")
                })
                .is_some_and(|value| value.eq_ignore_ascii_case(name.trim()));
        if matches {
            if let Some(pos) = block.find("<xdr:cNvPr ") {
                let tail = &block[pos..];
                if let Some(end) = tail.find('>') {
                    let tag = &tail[..end];
                    let replacement = if tag.contains("descr=\"") {
                        replace_attribute(tag, "descr", text)
                    } else {
                        tag.replacen(
                            "<xdr:cNvPr",
                            &format!("<xdr:cNvPr descr=\"{}\"", xml_attribute(text)),
                            1,
                        )
                    };
                    output.push_str(&block[..pos]);
                    output.push_str(&replacement);
                    output.push_str(&block[pos + end..]);
                    updated = true;
                    last = capture.end();
                    continue;
                }
            }
        }
        output.push_str(block);
        last = capture.end();
    }
    output.push_str(&drawing[last..]);
    if !updated {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("drawing has no picture named {name:?}"),
        ));
    }
    drawing = output;
    let temp = path.with_extension("alttext.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/drawings/drawing1.xml" {
            drawing.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read the worksheet scroll anchor cell (`sheetView/@topLeftCell`).
pub fn xlsx_sheet_top_left_cell(input: &Path) -> std::io::Result<Option<String>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    Ok(sheet_xml
        .find("<sheetView ")
        .and_then(|pos| {
            let tail = &sheet_xml[pos..];
            let end = tail.find('>')?;
            tag_attribute(&tail[..=end], "topLeftCell")
        })
        .map(|value| value.to_string()))
}

/// Set the worksheet scroll anchor cell (`sheetView/@topLeftCell`).
pub fn xlsx_set_sheet_top_left_cell(path: &Path, cell: &str) -> std::io::Result<()> {
    let cell = cell.trim().to_ascii_uppercase();
    let valid = !cell.is_empty()
        && cell
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic())
        && cell
            .chars()
            .all(|ch| ch.is_ascii_digit() || ch.is_ascii_uppercase());
    if !valid {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "top-left cell must be a cell reference like A1",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    if let Some(start) = sheet_xml.find("<sheetView ") {
        let tail = &sheet_xml[start..];
        let end = tail
            .find('>')
            .ok_or_else(|| invalid("malformed sheetView tag"))?;
        let tag = &tail[..end];
        let replacement = if tag.contains("topLeftCell=\"") {
            replace_attribute(tag, "topLeftCell", &cell)
        } else {
            tag.replacen(
                "<sheetView",
                &format!("<sheetView topLeftCell=\"{cell}\""),
                1,
            )
        };
        sheet_xml.replace_range(start..start + end + 1, &replacement);
    } else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet1 has no sheetView block",
        ));
    }
    let temp = path.with_extension("topleft.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read the worksheet right-to-left view flag (false when unset).
pub fn xlsx_sheet_right_to_left(input: &Path) -> std::io::Result<bool> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    Ok(sheet_xml
        .find("<sheetView ")
        .and_then(|pos| {
            let tail = &sheet_xml[pos..];
            let end = tail.find('>')?;
            tag_attribute(&tail[..=end], "rightToLeft")
        })
        .map(|value| value == "1")
        .unwrap_or(false))
}

/// Set the worksheet right-to-left view flag.
pub fn xlsx_set_sheet_right_to_left(path: &Path, right_to_left: bool) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let value = if right_to_left { "1" } else { "0" };
    if let Some(start) = sheet_xml.find("<sheetView ") {
        let tail = &sheet_xml[start..];
        let end = tail
            .find('>')
            .ok_or_else(|| invalid("malformed sheetView tag"))?;
        let tag = &tail[..end];
        let replacement = if tag.contains("rightToLeft=\"") {
            replace_attribute(tag, "rightToLeft", value)
        } else {
            tag.replacen(
                "<sheetView",
                &format!("<sheetView rightToLeft=\"{value}\""),
                1,
            )
        };
        sheet_xml.replace_range(start..start + end + 1, &replacement);
    } else if sheet_xml.contains("<sheetView>") {
        sheet_xml = sheet_xml.replacen(
            "<sheetView>",
            &format!("<sheetView rightToLeft=\"{value}\">"),
            1,
        );
    } else if sheet_xml.contains("<sheetViews>") {
        sheet_xml = sheet_xml.replacen(
            "<sheetViews>",
            &format!("<sheetViews><sheetView rightToLeft=\"{value}\"/>"),
            1,
        );
        sheet_xml = sheet_xml.replacen("<sheetViews><sheetViews>", "<sheetViews>", 1);
    } else {
        sheet_xml = sheet_xml.replacen(
            "</worksheet>",
            &format!("<sheetViews><sheetView rightToLeft=\"{value}\"/></sheetViews></worksheet>"),
            1,
        );
    }
    let temp = path.with_extension("rtl.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read whether worksheet grid lines are shown (true when unset).
pub fn xlsx_sheet_gridlines(input: &Path) -> std::io::Result<bool> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    Ok(sheet_xml
        .find("<sheetView ")
        .and_then(|pos| {
            let tail = &sheet_xml[pos..];
            let end = tail.find('>')?;
            tag_attribute(&tail[..=end], "showGridLines")
        })
        .map(|value| value != "0")
        .unwrap_or(true))
}

/// Read the `_xlnm.Print_Titles` defined name, when present.
pub fn xlsx_print_titles(input: &Path) -> std::io::Result<Option<String>> {
    let names = xlsx_defined_names(input)?;
    Ok(names
        .into_iter()
        .find(|entry| entry.name == "_xlnm.Print_Titles")
        .map(|entry| entry.value))
}

/// Write the `_xlnm.Print_Titles` defined name scoped to the first sheet.
pub fn xlsx_set_print_titles(path: &Path, titles: &str) -> std::io::Result<()> {
    let titles = titles.trim();
    if titles.is_empty() || titles.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "print titles must be 1-255 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheet = workbook_sheets(&workbook)
        .into_iter()
        .next()
        .map(|entry| entry.name)
        .ok_or_else(|| invalid("workbook has no sheets"))?;
    xlsx_set_defined_name(path, "_xlnm.Print_Titles", titles, Some(&sheet))
}

/// Rename one defined name while keeping its definition.
pub fn xlsx_rename_defined_name(path: &Path, from: &str, to: &str) -> std::io::Result<()> {
    let from = from.trim();
    let to = to.trim();
    if to.is_empty() || to.chars().count() > 255 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "defined name must be 1-255 characters",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let name_re = Regex::new(r#"<definedName\b[^>]*name="([^"]+)""#).unwrap();
    if name_re
        .captures_iter(&workbook)
        .any(|capture| capture.get(1).map(|m| m.as_str()) == Some(to))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("defined name {to:?} already exists"),
        ));
    }
    let block_re = Regex::new(r"(?s)<definedName\b[^>]*>.*?</definedName>").unwrap();
    let empty_re = Regex::new(r#"<definedName\b[^>]*/>"#).unwrap();
    let mut renamed = false;
    let mut output = String::with_capacity(workbook.len());
    let mut last = 0;
    for capture in block_re.find_iter(&workbook) {
        output.push_str(&workbook[last..capture.start()]);
        let block = capture.as_str();
        let tag_end = block.find('>').unwrap_or(0);
        let tag = &block[..=tag_end];
        let found = tag_attribute(tag, "name").unwrap_or_default();
        if found == from {
            let replacement = replace_attribute(tag, "name", to);
            output.push_str(&replacement);
            output.push_str(&block[tag_end + 1..]);
            renamed = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    if !renamed {
        for capture in empty_re.find_iter(&workbook) {
            output.push_str(&workbook[last..capture.start()]);
            let tag = capture.as_str();
            let found = tag_attribute(tag, "name").unwrap_or_default();
            if found == from {
                output.push_str(&replace_attribute(tag, "name", to));
                renamed = true;
            } else {
                output.push_str(tag);
            }
            last = capture.end();
        }
    }
    if !renamed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("workbook has no defined name {from:?}"),
        ));
    }
    output.push_str(&workbook[last..]);
    workbook = output;
    let temp = path.with_extension("rename.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/workbook.xml" {
            workbook.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove one defined name from the workbook.
pub fn xlsx_remove_defined_name(path: &Path, name: &str) -> std::io::Result<()> {
    let target = name.trim();
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let block_re = Regex::new(r"(?s)<definedName\b[^>]*>.*?</definedName>").unwrap();
    let empty_re = Regex::new(r#"<definedName\b[^>]*/>"#).unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(workbook.len());
    let mut last = 0;
    for capture in block_re.find_iter(&workbook) {
        output.push_str(&workbook[last..capture.start()]);
        let block = capture.as_str();
        let tag_end = block.find('>').unwrap_or(0);
        let found = tag_attribute(&block[..=tag_end], "name").unwrap_or_default();
        if found == target {
            removed = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    if !removed {
        for capture in empty_re.find_iter(&workbook) {
            output.push_str(&workbook[last..capture.start()]);
            let found = tag_attribute(capture.as_str(), "name").unwrap_or_default();
            if found == target {
                removed = true;
            } else {
                output.push_str(capture.as_str());
            }
            last = capture.end();
        }
    }
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("workbook has no defined name {target:?}"),
        ));
    }
    output.push_str(&workbook[last..]);
    workbook = output;
    let remaining = block_re.find_iter(&workbook).count() + empty_re.find_iter(&workbook).count();
    if let Some(start) = workbook.find("<definedNames") {
        if remaining == 0 {
            let tail = &workbook[start..];
            if let Some(end) = tail.find("</definedNames>") {
                workbook.replace_range(start..start + end + "</definedNames>".len(), "");
            }
        } else {
            let tail = &workbook[start..];
            if let Some(end) = tail.find('>') {
                let tag = &tail[..end];
                let replacement = replace_attribute(tag, "count", &remaining.to_string());
                workbook.replace_range(start..start + end + 1, &replacement);
            }
        }
    }
    let temp = path.with_extension("unname.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/workbook.xml" {
            workbook.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove one cell comment from the first worksheet.
pub fn xlsx_remove_comment(path: &Path, cell: &str) -> std::io::Result<()> {
    let target = cell.trim().to_ascii_uppercase();
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut comments = read_entry(&mut archive, "xl/comments1.xml").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no comments part",
        )
    })?;
    let block_re = Regex::new(r"(?s)<comment\b[^>]*>.*?</comment>").unwrap();
    let empty_re = Regex::new(r#"<comment\b[^>]*/>"#).unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(comments.len());
    let mut last = 0;
    for capture in block_re.find_iter(&comments) {
        output.push_str(&comments[last..capture.start()]);
        let block = capture.as_str();
        let tag_end = block.find('>').unwrap_or(0);
        let reference = tag_attribute(&block[..=tag_end], "ref").unwrap_or_default();
        if reference.eq_ignore_ascii_case(&target) {
            removed = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    if !removed {
        for capture in empty_re.find_iter(&comments) {
            output.push_str(&comments[last..capture.start()]);
            let reference = tag_attribute(capture.as_str(), "ref").unwrap_or_default();
            if reference.eq_ignore_ascii_case(&target) {
                removed = true;
            } else {
                output.push_str(capture.as_str());
            }
            last = capture.end();
        }
    }
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("sheet1 has no comment on {target:?}"),
        ));
    }
    output.push_str(&comments[last..]);
    comments = output;
    let temp = path.with_extension("commentremove.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/comments1.xml" {
            comments.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read manual row page breaks for the first worksheet.
pub fn xlsx_row_breaks(input: &Path) -> std::io::Result<Vec<u32>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let mut rows = Vec::new();
    let block_re = Regex::new(r"(?s)<rowBreaks\b[^>]*>.*?</rowBreaks>").unwrap();
    let block = block_re
        .find(&sheet_xml)
        .map(|found| found.as_str())
        .unwrap_or("");
    let break_re = Regex::new(r#"<brk\b[^>]*id="(\d+)""#).unwrap();
    for capture in break_re.captures_iter(block) {
        if let Some(value) = capture.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) {
            if !rows.contains(&value) {
                rows.push(value);
            }
        }
    }
    rows.sort_unstable();
    Ok(rows)
}

/// Read manual column page breaks for the first worksheet.
pub fn xlsx_col_breaks(input: &Path) -> std::io::Result<Vec<u32>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r"(?s)<colBreaks\b[^>]*>.*?</colBreaks>").unwrap();
    let block = block_re
        .find(&sheet_xml)
        .map(|found| found.as_str())
        .unwrap_or("");
    let mut cols = Vec::new();
    let break_re = Regex::new(r#"<brk\b[^>]*id="(\d+)""#).unwrap();
    for capture in break_re.captures_iter(block) {
        if let Some(value) = capture.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) {
            if !cols.contains(&value) {
                cols.push(value);
            }
        }
    }
    cols.sort_unstable();
    Ok(cols)
}

/// Replace manual column page breaks for the first worksheet.
pub fn xlsx_set_col_breaks(path: &Path, cols: &[u32]) -> std::io::Result<()> {
    if cols.iter().any(|col| !(1..=16_384).contains(col)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "column break must be 1-16384",
        ));
    }
    let mut cols: Vec<u32> = cols.to_vec();
    cols.sort_unstable();
    cols.dedup();
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r"(?s)<colBreaks\b[^>]*>.*?</colBreaks>").unwrap();
    sheet_xml = block_re.replace_all(&sheet_xml, "").to_string();
    if !cols.is_empty() {
        let mut block = format!(
            "<colBreaks count=\"{}\" manualBreakCount=\"{}\">",
            cols.len(),
            cols.len()
        );
        for col in &cols {
            block.push_str(&format!("<brk id=\"{col}\" max=\"1048575\" man=\"1\"/>"));
        }
        block.push_str("</colBreaks>");
        sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    }
    let temp = path.with_extension("colbreaks.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove every manual page break (row and column) from the first worksheet.
pub fn xlsx_clear_page_breaks(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let breaks_re = Regex::new(r"(?s)<rowBreaks\b[^>]*?(?:/>|>.*?</rowBreaks>)").unwrap();
    let cols_re = Regex::new(r"(?s)<colBreaks\b[^>]*?(?:/>|>.*?</colBreaks>)").unwrap();
    let without_rows = breaks_re.replace_all(&sheet_xml, "");
    let cleared = cols_re.replace_all(without_rows.as_ref(), "").to_string();
    if cleared == sheet_xml {
        return Ok(());
    }
    let temp = path.with_extension("clearbreaks.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            cleared.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Replace manual row page breaks for the first worksheet.
pub fn xlsx_set_row_breaks(path: &Path, rows: &[u32]) -> std::io::Result<()> {
    if rows.iter().any(|row| !(1..=1_048_576).contains(row)) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "row break must be 1-1048576",
        ));
    }
    let mut rows: Vec<u32> = rows.to_vec();
    rows.sort_unstable();
    rows.dedup();
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r"(?s)<rowBreaks\b[^>]*>.*?</rowBreaks>").unwrap();
    sheet_xml = block_re.replace_all(&sheet_xml, "").to_string();
    if !rows.is_empty() {
        let mut block = format!(
            "<rowBreaks count=\"{}\" manualBreakCount=\"{}\">",
            rows.len(),
            rows.len()
        );
        for row in &rows {
            block.push_str(&format!("<brk id=\"{row}\" max=\"16383\" man=\"1\"/>"));
        }
        block.push_str("</rowBreaks>");
        sheet_xml = sheet_xml.replacen("</worksheet>", &format!("{block}</worksheet>"), 1);
    }
    let temp = path.with_extension("rowbreaks.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove the sheetProtection block from the first worksheet.
pub fn xlsx_clear_sheet_protection(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let empty_re = Regex::new(r#"<sheetProtection\b[^>]*/>"#).unwrap();
    let block_re = Regex::new(r"(?s)<sheetProtection\b[^>]*>.*?</sheetProtection>").unwrap();
    if !sheet_xml.contains("<sheetProtection") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet1 is not protected",
        ));
    }
    sheet_xml = block_re.replace_all(&sheet_xml, "").to_string();
    sheet_xml = empty_re.replace_all(&sheet_xml, "").to_string();
    let temp = path.with_extension("unprotect.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove one worksheet data-validation entry by its sqref range.
pub fn xlsx_remove_data_validation(path: &Path, range: &str) -> std::io::Result<()> {
    let target = range.trim().replace('$', "");
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r"(?s)<dataValidation\b[^>]*>.*?</dataValidation>").unwrap();
    let empty_re = Regex::new(r#"<dataValidation\b[^>]*/>"#).unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in block_re.find_iter(&sheet_xml) {
        output.push_str(&sheet_xml[last..capture.start()]);
        let block = capture.as_str();
        let tag_end = block.find('>').unwrap_or(0);
        let sqref = tag_attribute(&block[..=tag_end], "sqref")
            .unwrap_or_default()
            .replace('$', "");
        if sqref.eq_ignore_ascii_case(&target) {
            removed = true;
        } else {
            output.push_str(block);
        }
        last = capture.end();
    }
    if !removed {
        for capture in empty_re.find_iter(&sheet_xml) {
            output.push_str(&sheet_xml[last..capture.start()]);
            let sqref = tag_attribute(capture.as_str(), "sqref")
                .unwrap_or_default()
                .replace('$', "");
            if sqref.eq_ignore_ascii_case(&target) {
                removed = true;
            } else {
                output.push_str(capture.as_str());
            }
            last = capture.end();
        }
    }
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("sheet1 has no data validation for {target:?}"),
        ));
    }
    output.push_str(&sheet_xml[last..]);
    sheet_xml = output;
    let remaining = block_re.find_iter(&sheet_xml).count() + empty_re.find_iter(&sheet_xml).count();
    if let Some(start) = sheet_xml.find("<dataValidations") {
        if remaining == 0 {
            let tail = &sheet_xml[start..];
            if let Some(end) = tail.find("</dataValidations>") {
                sheet_xml.replace_range(start..start + end + "</dataValidations>".len(), "");
            }
        } else {
            let tail = &sheet_xml[start..];
            if let Some(end) = tail.find('>') {
                let tag = &tail[..end];
                let replacement = replace_attribute(tag, "count", &remaining.to_string());
                sheet_xml.replace_range(start..start + end + 1, &replacement);
            }
        }
    }
    let temp = path.with_extension("dvremove.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove one worksheet hyperlink by cell reference.
pub fn xlsx_remove_hyperlink(path: &Path, cell: &str) -> std::io::Result<()> {
    let target = cell.trim().to_ascii_uppercase();
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let link_re = Regex::new(r#"<hyperlink\b[^>]*/>"#).unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(sheet_xml.len());
    let mut last = 0;
    for capture in link_re.find_iter(&sheet_xml) {
        output.push_str(&sheet_xml[last..capture.start()]);
        let tag = capture.as_str();
        let reference = tag_attribute(tag, "ref").unwrap_or_default();
        if reference.eq_ignore_ascii_case(&target) {
            removed = true;
        } else {
            output.push_str(tag);
        }
        last = capture.end();
    }
    output.push_str(&sheet_xml[last..]);
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("sheet1 has no hyperlink on {target:?}"),
        ));
    }
    sheet_xml = output;
    let remaining = link_re.find_iter(&sheet_xml).count();
    if remaining == 0 {
        let block_re = Regex::new(r"(?s)<hyperlinks\b[^>]*>.*?</hyperlinks>").unwrap();
        sheet_xml = block_re.replace_all(&sheet_xml, "").to_string();
    }
    let temp = path.with_extension("linkremove.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove the `_xlnm.Print_Area` defined name from the workbook.
pub fn xlsx_clear_print_area(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let block_re =
        Regex::new(r#"(?s)<definedName\b[^>]*name="_xlnm\.Print_Area"[^>]*>.*?</definedName>"#)
            .unwrap();
    let empty_re = Regex::new(r#"<definedName\b[^>]*name="_xlnm\.Print_Area"[^>]*/>"#).unwrap();
    let mut removed = false;
    let mut output = String::with_capacity(workbook.len());
    let mut last = 0;
    for capture in block_re.find_iter(&workbook) {
        output.push_str(&workbook[last..capture.start()]);
        removed = true;
        last = capture.end();
    }
    if !removed {
        for capture in empty_re.find_iter(&workbook) {
            output.push_str(&workbook[last..capture.start()]);
            removed = true;
            last = capture.end();
        }
    }
    if !removed {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "workbook has no print area",
        ));
    }
    output.push_str(&workbook[last..]);
    workbook = output;
    let name_re = Regex::new(r#"<definedName\b"#).unwrap();
    let remaining = name_re.find_iter(&workbook).count();
    if let Some(start) = workbook.find("<definedNames") {
        if remaining == 0 {
            let tail = &workbook[start..];
            if let Some(end) = tail.find("</definedNames>") {
                workbook.replace_range(start..start + end + "</definedNames>".len(), "");
            }
        } else {
            let tail = &workbook[start..];
            if let Some(end) = tail.find('>') {
                let tag = &tail[..end];
                let replacement = replace_attribute(tag, "count", &remaining.to_string());
                workbook.replace_range(start..start + end + 1, &replacement);
            }
        }
    }
    let temp = path.with_extension("printarea.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/workbook.xml" {
            workbook.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove the header/footer block from the first worksheet.
pub fn xlsx_clear_header_footer(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r"(?s)<headerFooter\b[^>]*>.*?</headerFooter>").unwrap();
    let empty_re = Regex::new(r#"<headerFooter\b[^>]*/>"#).unwrap();
    let before = sheet_xml.clone();
    sheet_xml = block_re.replace_all(&sheet_xml, "").to_string();
    sheet_xml = empty_re.replace_all(&sheet_xml, "").to_string();
    if sheet_xml == before {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet1 has no header/footer",
        ));
    }
    let temp = path.with_extension("hffclear.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Show or hide worksheet grid lines.
pub fn xlsx_set_sheet_gridlines(path: &Path, show: bool) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let value = if show { "1" } else { "0" };
    if let Some(start) = sheet_xml.find("<sheetView ") {
        let tail = &sheet_xml[start..];
        let end = tail
            .find('>')
            .ok_or_else(|| invalid("malformed sheetView tag"))?;
        let tag = &tail[..end];
        let replacement = if tag.contains("showGridLines=\"") {
            replace_attribute(tag, "showGridLines", value)
        } else {
            tag.replacen(
                "<sheetView",
                &format!("<sheetView showGridLines=\"{value}\""),
                1,
            )
        };
        sheet_xml.replace_range(start..start + end + 1, &replacement);
    } else if sheet_xml.contains("<sheetView>") {
        sheet_xml = sheet_xml.replacen(
            "<sheetView>",
            &format!("<sheetView showGridLines=\"{value}\">"),
            1,
        );
    } else if sheet_xml.contains("<sheetViews>") {
        sheet_xml = sheet_xml.replacen(
            "<sheetViews>",
            &format!("<sheetViews><sheetView showGridLines=\"{value}\"/>"),
            1,
        );
        sheet_xml = sheet_xml.replacen("<sheetViews><sheetViews>", "<sheetViews>", 1);
    } else {
        sheet_xml = sheet_xml.replacen(
            "</worksheet>",
            &format!("<sheetViews><sheetView showGridLines=\"{value}\"/></sheetViews></worksheet>"),
            1,
        );
    }
    let temp = path.with_extension("grid.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Read the worksheet zoom percentage (100 when unset).
pub fn xlsx_sheet_zoom(input: &Path) -> std::io::Result<u32> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    Ok(sheet_xml
        .find("<sheetView ")
        .and_then(|pos| {
            let tail = &sheet_xml[pos..];
            let end = tail.find('>')?;
            tag_attribute(&tail[..=end], "zoomScale")
        })
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(100))
}

/// Set the worksheet zoom percentage (Excel accepts 10-400).
pub fn xlsx_set_sheet_zoom(path: &Path, percent: u32) -> std::io::Result<()> {
    if !(10..=400).contains(&percent) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "zoom scale must be 10-400",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    if let Some(start) = sheet_xml.find("<sheetView ") {
        let tail = &sheet_xml[start..];
        let end = tail
            .find('>')
            .ok_or_else(|| invalid("malformed sheetView tag"))?;
        let tag = &tail[..end];
        let replacement = if tag.contains("zoomScale=\"") {
            replace_attribute(tag, "zoomScale", &percent.to_string())
        } else {
            tag.replacen(
                "<sheetView",
                &format!("<sheetView zoomScale=\"{percent}\""),
                1,
            )
        };
        sheet_xml.replace_range(start..start + end + 1, &replacement);
    } else if sheet_xml.contains("<sheetView>") {
        sheet_xml = sheet_xml.replacen(
            "<sheetView>",
            &format!("<sheetView zoomScale=\"{percent}\">"),
            1,
        );
    } else if sheet_xml.contains("<sheetViews>") {
        sheet_xml = sheet_xml.replacen(
            "<sheetViews>",
            &format!("<sheetViews><sheetView zoomScale=\"{percent}\"/>"),
            1,
        );
        sheet_xml = sheet_xml.replacen("<sheetViews><sheetViews>", "<sheetViews>", 1);
    } else {
        sheet_xml = sheet_xml.replacen(
            "</worksheet>",
            &format!("<sheetViews><sheetView zoomScale=\"{percent}\"/></sheetViews></worksheet>"),
            1,
        );
    }
    let temp = path.with_extension("zoom.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Set (or replace) the worksheet auto-filter range.
pub fn xlsx_set_auto_filter(path: &Path, range: &str) -> std::io::Result<()> {
    let range = range.trim().to_ascii_uppercase();
    let valid = Regex::new(r"^[A-Z]+[0-9]+(:[A-Z]+[0-9]+)?$")
        .unwrap()
        .is_match(&range);
    if !valid {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "auto-filter range must be like A1:B10",
        ));
    }
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r"(?s)<autoFilter\b[^>]*>.*?</autoFilter>").unwrap();
    let empty_re = Regex::new(r#"<autoFilter\b[^>]*/>"#).unwrap();
    sheet_xml = block_re.replace_all(&sheet_xml, "").to_string();
    sheet_xml = empty_re.replace_all(&sheet_xml, "").to_string();
    let anchor = [
        "<mergeCells",
        "<conditionalFormatting",
        "<dataValidations",
        "<hyperlinks",
        "<printOptions",
    ]
    .iter()
    .filter_map(|marker| sheet_xml.find(marker))
    .min()
    .or_else(|| sheet_xml.find("</worksheet>"))
    .ok_or_else(|| invalid("sheet1 has no closing worksheet tag"))?;
    let tag = format!("<autoFilter ref=\"{range}\"/>");
    sheet_xml.insert_str(anchor, &tag);
    let temp = path.with_extension("filterset.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let part = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if part == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&part, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove the worksheet auto-filter block.
pub fn xlsx_clear_auto_filter(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let block_re = Regex::new(r"(?s)<autoFilter\b[^>]*>.*?</autoFilter>").unwrap();
    let empty_re = Regex::new(r#"<autoFilter\b[^>]*/>"#).unwrap();
    sheet_xml = block_re.replace_all(&sheet_xml, "").to_string();
    let before = sheet_xml.clone();
    sheet_xml = empty_re.replace_all(&sheet_xml, "").to_string();
    if sheet_xml == before {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet1 has no auto-filter",
        ));
    }
    let temp = path.with_extension("filterclear.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// Remove frozen panes from the first worksheet view.
pub fn xlsx_clear_freeze_panes(path: &Path) -> std::io::Result<()> {
    let source = std::fs::File::open(path)?;
    let mut archive = zip::ZipArchive::new(source).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let mut sheet_xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml")?;
    let pane_re = Regex::new(r#"<pane\b[^>]*/>"#).unwrap();
    if !pane_re.is_match(&sheet_xml) || !sheet_xml.contains("state=\"frozen\"") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "sheet1 has no frozen pane",
        ));
    }
    sheet_xml = pane_re.replace_all(&sheet_xml, "").to_string();
    let selection_re = Regex::new(r#"<selection\b[^>]*/>"#).unwrap();
    sheet_xml = selection_re.replace_all(&sheet_xml, "").to_string();
    let temp = path.with_extension("freeze.tmp");
    let target_file = std::fs::File::create(&temp)?;
    let mut writer = zip::ZipWriter::new(target_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buffer)?;
        let payload = if name == "xl/worksheets/sheet1.xml" {
            sheet_xml.as_bytes().to_vec()
        } else {
            buffer
        };
        writer
            .start_file(&name, options)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::io::Write::write_all(&mut writer, &payload)?;
    }
    writer
        .finish()
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

/// One Excel table object referenced from a worksheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableInfo {
    pub sheet: String,
    pub name: String,
    /// Table range such as `A1:C4`.
    pub range: String,
    /// Column header names in table order.
    pub columns: Vec<String>,
}

/// Read table objects attached to one worksheet.
pub fn xlsx_tables(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<TableInfo>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| invalid("xlsx sheet has no relationship target"))?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let directory = normalized
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default();
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
    let sheet_rels = read_entry(&mut archive, &format!("{directory}/_rels/{file_name}.rels"))
        .unwrap_or_default();
    let mut tables = Vec::new();
    for table_target in relationships_of_type(&sheet_rels, "/table") {
        let table_path = resolve_part(&directory, &table_target);
        let xml = match read_entry(&mut archive, &table_path) {
            Ok(xml) => xml,
            Err(_) => continue,
        };
        let Some(open) = xml.find("<table ") else {
            continue;
        };
        let tail = &xml[open..];
        let Some(tag_end) = tail.find('>') else {
            continue;
        };
        let tag = &tail[..=tag_end];
        let name = tag_attribute(tag, "name").unwrap_or_default();
        let range = tag_attribute(tag, "ref").unwrap_or_default();
        let mut columns = Vec::new();
        let mut rest = &tail[tag_end..];
        while let Some(pos) = rest.find("<tableColumn ") {
            let column_tail = &rest[pos..];
            let Some(open_end) = column_tail.find('>') else {
                break;
            };
            if let Some(column_name) = tag_attribute(&column_tail[..=open_end], "name") {
                columns.push(column_name);
            }
            rest = &column_tail[open_end + 1..];
        }
        tables.push(TableInfo {
            sheet: selected.name.clone(),
            name,
            range,
            columns,
        });
    }
    Ok(tables)
}

/// One embedded picture referenced from a worksheet drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    pub sheet: String,
    /// Picture name from `cNvPr/@name` when present.
    pub name: Option<String>,
    /// Top-left anchor cell such as `A1` when the anchor is parseable.
    pub anchor: Option<String>,
    /// Media part path such as `xl/media/image1.png`.
    pub media: String,
}

/// Read pictures embedded in one worksheet drawing.
pub fn xlsx_images(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<ImageInfo>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| invalid("xlsx sheet has no relationship target"))?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let directory = normalized
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default();
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
    let sheet_rels = read_entry(&mut archive, &format!("{directory}/_rels/{file_name}.rels"))
        .unwrap_or_default();
    let drawings = relationships_of_type(&sheet_rels, "/drawing");
    let mut images = Vec::new();
    let pic_re = Regex::new(r"(?s)<xdr:pic\b.*?</xdr:pic>").unwrap();
    for drawing_target in drawings {
        let drawing_path = resolve_part(&directory, &drawing_target);
        let drawing_xml = read_entry(&mut archive, &drawing_path).unwrap_or_default();
        let drawing_directory = drawing_path
            .rsplit_once('/')
            .map(|(dir, _)| dir.to_string())
            .unwrap_or_default();
        let drawing_file = drawing_path.rsplit('/').next().unwrap_or(&drawing_path);
        let drawing_rels = read_entry(
            &mut archive,
            &format!("{drawing_directory}/_rels/{drawing_file}.rels"),
        )
        .unwrap_or_default();
        for capture in pic_re.find_iter(&drawing_xml) {
            let block = capture.as_str();
            let name = block.find("<xdr:cNvPr").and_then(|start| {
                let tail = &block[start..];
                let open = tail.find('>')?;
                tag_attribute(&tail[..=open], "name")
            });
            let anchor = drawing_xml[..capture.start()]
                .rfind("<xdr:from")
                .and_then(|start| {
                    let tail = &drawing_xml[start..];
                    let col = tail
                        .find("<xdr:col>")
                        .and_then(|pos| tail[pos + 9..].split('<').next())
                        .and_then(|value| value.parse::<u32>().ok())?;
                    let row = tail
                        .find("<xdr:row>")
                        .and_then(|pos| tail[pos + 9..].split('<').next())
                        .and_then(|value| value.parse::<u32>().ok())?;
                    Some(format!("{}{}", column_number_to_letters(col + 1), row + 1))
                });
            let rid = block.find("<a:blip").and_then(|start| {
                let tail = &block[start..];
                let open = tail.find('>')?;
                tag_attribute(&tail[..=open], "r:embed")
            });
            let media = rid
                .and_then(|rid| relationship_target(&drawing_rels, &rid))
                .map(|target| resolve_part(&drawing_directory, &target))
                .unwrap_or_default();
            if media.is_empty() {
                continue;
            }
            images.push(ImageInfo {
                sheet: selected.name.clone(),
                name,
                anchor,
                media,
            });
        }
    }
    Ok(images)
}

/// One chart read from a worksheet drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartInfo {
    pub sheet: String,
    /// Chart family such as `bar`, `line`, `pie`, `scatter`.
    pub kind: String,
    pub title: Option<String>,
    /// Series names in chart order.
    pub series: Vec<String>,
}

/// Read embedded charts for one worksheet.
pub fn xlsx_charts(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<ChartInfo>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let directory = normalized
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default();
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
    let sheet_rels_path = format!("{directory}/_rels/{file_name}.rels");
    let sheet_rels = read_entry(&mut archive, &sheet_rels_path).unwrap_or_default();
    let drawings = relationships_of_type(&sheet_rels, "/drawing");
    let mut charts = Vec::new();
    for drawing_target in drawings {
        let drawing_path = resolve_part(&directory, &drawing_target);
        let drawing_xml = match read_entry(&mut archive, &drawing_path) {
            Ok(xml) => xml,
            Err(_) => continue,
        };
        if !drawing_xml.contains("<c:chart") {
            continue;
        }
        let drawing_directory = drawing_path
            .rsplit_once('/')
            .map(|(dir, _)| dir.to_string())
            .unwrap_or_default();
        let drawing_file = drawing_path.rsplit('/').next().unwrap_or(&drawing_path);
        let drawing_rels_path = format!("{drawing_directory}/_rels/{drawing_file}.rels");
        let drawing_rels = match read_entry(&mut archive, &drawing_rels_path) {
            Ok(xml) => xml,
            Err(_) => continue,
        };
        let chart_parts = relationships_of_type(&drawing_rels, "/chart");
        for chart_target in chart_parts {
            let chart_path = resolve_part(&drawing_directory, &chart_target);
            let chart_xml = match read_entry(&mut archive, &chart_path) {
                Ok(xml) => xml,
                Err(_) => continue,
            };
            let kind = chart_kind(&chart_xml).unwrap_or_else(|| "unknown".to_string());
            let title = chart_title(&chart_xml);
            let series = chart_series(&chart_xml);
            charts.push(ChartInfo {
                sheet: selected.name.clone(),
                kind,
                title,
                series,
            });
        }
    }
    Ok(charts)
}

fn resolve_part(directory: &str, target: &str) -> String {
    if let Some(stripped) = target.strip_prefix('/') {
        return stripped.to_string();
    }
    if target.starts_with("xl/") {
        return target.to_string();
    }
    let mut parts: Vec<&str> = directory
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    for segment in target.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn relationships_of_type(rels: &str, suffix: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = rels;
    while let Some(start) = rest.find("<Relationship ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else {
            break;
        };
        let tag = &tail[..=open];
        if tag_attribute(tag, "Type")
            .map(|kind| kind.ends_with(suffix))
            .unwrap_or(false)
        {
            if let Some(target) = tag_attribute(tag, "Target") {
                out.push(target);
            }
        }
        rest = &tail[open + 1..];
    }
    out
}

fn chart_kind(xml: &str) -> Option<String> {
    for kind in [
        "bar",
        "bar3D",
        "line",
        "line3D",
        "pie",
        "pie3D",
        "doughnut",
        "area",
        "area3D",
        "scatter",
        "radar",
        "bubble",
        "stock",
        "surface",
        "surface3D",
    ] {
        if xml.contains(&format!("<c:{kind}Chart")) {
            let base = kind.trim_end_matches("3D");
            return Some(base.to_string());
        }
    }
    None
}

fn chart_title(xml: &str) -> Option<String> {
    let start = xml.find("<c:title")?;
    let tail = &xml[start..];
    let end = tail.find("</c:title>")?;
    let block = &tail[..end];
    let text_re = Regex::new(r"<a:t>(.*?)</a:t>").unwrap();
    let text: String = text_re
        .captures_iter(block)
        .map(|capture| xml_unescape(capture.get(1).map(|m| m.as_str()).unwrap_or_default()))
        .collect();
    if text.is_empty() {
        let formula_re = Regex::new(r"<c:f>(.*?)</c:f>").unwrap();
        return formula_re
            .captures(block)
            .map(|capture| xml_unescape(capture.get(1).map(|m| m.as_str()).unwrap_or_default()));
    }
    Some(text)
}

fn chart_series(xml: &str) -> Vec<String> {
    let ser_re = Regex::new(r"(?s)<c:ser\b.*?</c:ser>").unwrap();
    let value_re = Regex::new(r"<c:(?:v|f)>(.*?)</c:(?:v|f)>").unwrap();
    let mut out = Vec::new();
    for (index, capture) in ser_re.find_iter(xml).enumerate() {
        let block = capture.as_str();
        let start = block.find("<c:tx").unwrap_or(0);
        let tail = &block[start..];
        let end = tail.find("</c:tx>").unwrap_or(tail.len());
        let tx = &tail[..end];
        let name = value_re
            .captures(tx)
            .map(|capture| xml_unescape(capture.get(1).map(|m| m.as_str()).unwrap_or_default()))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| format!("Series {}", index + 1));
        out.push(name);
    }
    out
}

/// Used range of one worksheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetDimension {
    pub sheet: String,
    /// Used range such as `A1:C9`, or `A1` for a single cell.
    pub range: String,
    pub rows: u32,
    pub cols: u32,
}

/// Read the used range of one worksheet, deriving it when `dimension` is absent.
pub fn xlsx_sheet_dimension(input: &Path, sheet: Option<&str>) -> std::io::Result<SheetDimension> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    if let Some(tag) = sheet_xml.find("<dimension ").map(|start| {
        let tail = &sheet_xml[start..];
        let open = tail.find('>').unwrap_or(tail.len() - 1);
        &tail[..=open]
    }) {
        if let Some(reference) = tag_attribute(tag, "ref") {
            let (rows, cols) = dimension_extent(&reference);
            return Ok(SheetDimension {
                sheet: selected.name.clone(),
                range: reference,
                rows,
                cols,
            });
        }
    }
    let mut max_row = 0u32;
    let mut max_col = 0u32;
    let row_tag_re = Regex::new(r"<row\b[^>]*>").unwrap();
    let cell_re = Regex::new(r#"<c\b[^>]*r=\"([A-Z]+)([0-9]+)\""#).unwrap();
    for capture in row_tag_re.find_iter(&sheet_xml) {
        if let Some(row) = tag_attribute(capture.as_str(), "r").and_then(|v| v.parse().ok()) {
            max_row = max_row.max(row);
        }
    }
    for capture in cell_re.captures_iter(&sheet_xml) {
        let letters = capture.get(1).map(|m| m.as_str()).unwrap_or_default();
        let row = capture
            .get(2)
            .and_then(|m| m.as_str().parse::<u32>().ok())
            .unwrap_or(0);
        max_row = max_row.max(row);
        max_col = max_col.max(column_letters_to_number(letters));
    }
    if max_row == 0 || max_col == 0 {
        return Ok(SheetDimension {
            sheet: selected.name.clone(),
            range: "A1".to_string(),
            rows: 0,
            cols: 0,
        });
    }
    let range = format!("A1:{}{max_row}", column_number_to_letters(max_col));
    Ok(SheetDimension {
        sheet: selected.name.clone(),
        range,
        rows: max_row,
        cols: max_col,
    })
}

fn dimension_extent(reference: &str) -> (u32, u32) {
    let mut parts = reference.split(':');
    let start = parts.next().unwrap_or(reference);
    let end = parts.next().unwrap_or(start);
    let parse = |cell: &str| -> (u32, u32) {
        let letters: String = cell
            .chars()
            .take_while(|ch| ch.is_ascii_alphabetic())
            .collect();
        let row = cell[letters.len()..].parse::<u32>().unwrap_or(0);
        (row, column_letters_to_number(&letters))
    };
    let (start_row, start_col) = parse(start);
    let (end_row, end_col) = parse(end);
    let rows = end_row.saturating_sub(start_row) + 1;
    let cols = end_col.saturating_sub(start_col) + 1;
    (rows, cols)
}

fn column_letters_to_number(letters: &str) -> u32 {
    let mut value = 0u32;
    for ch in letters.chars() {
        value = value * 26 + (ch as u32 - 'A' as u32 + 1);
    }
    value
}

fn column_number_to_letters(mut column: u32) -> String {
    let mut out = String::new();
    while column > 0 {
        let remainder = ((column - 1) % 26) as u8;
        out.insert(0, (b'A' + remainder) as char);
        column = (column - 1) / 26;
    }
    out
}

/// One workbook-level defined name read from `workbook.xml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinedName {
    pub name: String,
    /// Referred range or constant text, e.g. `one!$A$1:$C$9`.
    pub value: String,
    /// Owning sheet name when `localSheetId` is present.
    pub scope: Option<String>,
    pub hidden: bool,
}

/// Read all workbook defined names.
pub fn xlsx_defined_names(input: &Path) -> std::io::Result<Vec<DefinedName>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheets = workbook_sheets(&workbook);
    let tag_re = Regex::new(r"<definedName\b[^>]*>.*?</definedName>").unwrap();
    let mut out = Vec::new();
    for capture in tag_re.find_iter(&workbook) {
        let block = capture.as_str();
        let open = block.find('>').unwrap_or(block.len());
        let tag = &block[..=open.min(block.len() - 1)];
        let name = tag_attribute(tag, "name").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let value = xml_unescape(&block[open + 1..])
            .trim_end_matches("</definedName>")
            .to_string();
        let scope = tag_attribute(tag, "localSheetId")
            .and_then(|id| id.parse::<usize>().ok())
            .and_then(|id| sheets.get(id).map(|sheet| sheet.name.clone()));
        out.push(DefinedName {
            name,
            value,
            scope,
            hidden: tag_attribute(tag, "hidden").as_deref() == Some("1"),
        });
    }
    Ok(out)
}

/// One hyperlink read from an xlsx worksheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellHyperlink {
    pub cell: String,
    /// External URL or internal location such as `Sheet1!A1`.
    pub target: String,
    /// Optional display text shown in the cell.
    pub display: Option<String>,
    /// True when the link opens an internal workbook location instead of a URL.
    pub internal: bool,
}

/// Read cell hyperlinks for one worksheet.
pub fn xlsx_hyperlinks(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<CellHyperlink>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let directory = normalized
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default();
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
    let sheet_rels_path = format!("{directory}/_rels/{file_name}.rels");
    let sheet_rels = read_entry(&mut archive, &sheet_rels_path).unwrap_or_default();
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let mut links = Vec::new();
    let mut rest = sheet_xml.as_str();
    while let Some(start) = rest.find("<hyperlink ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else {
            break;
        };
        let tag = &tail[..=open];
        let cell = tag_attribute(tag, "ref").unwrap_or_default();
        let display = tag_attribute(tag, "display").map(|value| xml_unescape(&value));
        let location = tag_attribute(tag, "location").map(|value| xml_unescape(&value));
        let rel_id = tag_attribute(tag, "r:id");
        let relation = rel_id
            .as_deref()
            .and_then(|id| relationship_attributes(&sheet_rels, id));
        if let Some(location) = location {
            links.push(CellHyperlink {
                cell,
                target: location,
                display,
                internal: true,
            });
        } else if let Some((target, external)) = relation {
            links.push(CellHyperlink {
                cell,
                target,
                display,
                internal: !external,
            });
        }
        rest = &tail[open + 1..];
    }
    Ok(links)
}

fn relationship_attributes(rels: &str, id: &str) -> Option<(String, bool)> {
    let mut rest = rels;
    while let Some(start) = rest.find("<Relationship ") {
        let tail = &rest[start..];
        let open = tail.find('>')?;
        let tag = &tail[..=open];
        if tag_attribute(tag, "Id").as_deref() == Some(id) {
            let target = tag_attribute(tag, "Target")?;
            let external = tag_attribute(tag, "TargetMode").as_deref() == Some("External");
            return Some((xml_unescape(&target), external));
        }
        rest = &tail[open + 1..];
    }
    None
}

/// One cell comment read from an xlsx workbook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellComment {
    pub sheet: String,
    pub cell: String,
    pub author: Option<String>,
    pub text: String,
}

/// Read cell comments for one worksheet.
pub fn xlsx_comments(input: &Path, sheet: Option<&str>) -> std::io::Result<Vec<CellComment>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let directory = normalized
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default();
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
    let sheet_rels_path = format!("{directory}/_rels/{file_name}.rels");
    let sheet_rels = read_entry(&mut archive, &sheet_rels_path).unwrap_or_default();
    let mut comments_target = None;
    let mut rest = sheet_rels.as_str();
    while let Some(start) = rest.find("<Relationship ") {
        let tail = &rest[start..];
        let Some(open) = tail.find('>') else {
            break;
        };
        let tag = &tail[..=open];
        if tag_attribute(tag, "Type")
            .map(|kind| kind.ends_with("/comments"))
            .unwrap_or(false)
        {
            comments_target = tag_attribute(tag, "Target");
            break;
        }
        rest = &tail[open + 1..];
    }
    let Some(comments_target) = comments_target else {
        return Ok(Vec::new());
    };
    let comments_path = if let Some(stripped) = comments_target.strip_prefix('/') {
        stripped.to_string()
    } else if comments_target.starts_with("xl/") {
        comments_target
    } else if let Some(rest) = comments_target.strip_prefix("../") {
        format!("xl/{rest}")
    } else {
        format!("{directory}/{comments_target}")
    };
    let comments_xml = read_entry(&mut archive, &comments_path)?;
    let authors: Vec<String> = {
        let author_re = Regex::new(r"<author>(.*?)</author>").unwrap();
        author_re
            .captures_iter(&comments_xml)
            .map(|capture| xml_unescape(capture.get(1).map(|m| m.as_str()).unwrap_or_default()))
            .collect()
    };
    let comment_re = Regex::new(r#"(?s)<comment\b[^>]*>.*?</comment>"#).unwrap();
    let text_re = Regex::new(r"<t\b[^>]*>(.*?)</t>").unwrap();
    let mut out = Vec::new();
    for capture in comment_re.find_iter(&comments_xml) {
        let block = capture.as_str();
        let cell = tag_attribute(block, "ref").unwrap_or_default();
        if cell.is_empty() {
            continue;
        }
        let author = tag_attribute(block, "authorId")
            .and_then(|id| id.parse::<usize>().ok())
            .and_then(|id| authors.get(id).cloned());
        let text: String = text_re
            .captures_iter(block)
            .map(|capture| xml_unescape(capture.get(1).map(|m| m.as_str()).unwrap_or_default()))
            .collect();
        out.push(CellComment {
            sheet: selected.name.clone(),
            cell,
            author,
            text,
        });
    }
    Ok(out)
}

/// Worksheet tab color read from `<sheetPr><tabColor>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetTabColor {
    pub sheet: String,
    /// ARGB hex color such as `FFFF0000`, when the tab is colored.
    pub color: Option<String>,
}

/// Read the tab color of every worksheet in an xlsx workbook.
pub fn xlsx_sheet_tab_colors(input: &Path) -> std::io::Result<Vec<SheetTabColor>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let mut out = Vec::new();
    for sheet in &sheets {
        let target = relationship_target(&rels, &sheet.rid)
            .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()));
        let color = if let Some(target) = target {
            let normalized = if let Some(stripped) = target.strip_prefix('/') {
                stripped.to_string()
            } else if target.starts_with("xl/") {
                target
            } else {
                format!("xl/{}", target.trim_start_matches("./"))
            };
            read_entry(&mut archive, &normalized).ok().and_then(|xml| {
                let start = xml.find("<tabColor ")?;
                let tail = &xml[start..];
                let open = tail.find('>')?;
                tag_attribute(&tail[..=open], "rgb")
            })
        } else {
            None
        };
        out.push(SheetTabColor {
            sheet: sheet.name.clone(),
            color,
        });
    }
    Ok(out)
}

/// Row and column outline groups read from an xlsx worksheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutlineInfo {
    pub rows: Vec<OutlineGroup>,
    pub cols: Vec<OutlineGroup>,
}

/// Read row/column outline levels for one worksheet.
pub fn xlsx_outline(input: &Path, sheet: Option<&str>) -> std::io::Result<OutlineInfo> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let row_re = Regex::new(r"<row\b[^>]*>").unwrap();
    let col_re = Regex::new(r"<col\b[^>]*/>|<col\b[^>]*>").unwrap();
    let mut rows = Vec::new();
    for capture in row_re.find_iter(&sheet_xml) {
        let tag = capture.as_str();
        let Some(level) = tag_attribute(tag, "outlineLevel").and_then(|v| v.parse::<u8>().ok())
        else {
            continue;
        };
        let index = tag_attribute(tag, "r").unwrap_or_default();
        let hidden = tag_attribute(tag, "hidden").as_deref() == Some("1");
        let collapsed = tag_attribute(tag, "collapsed").as_deref() == Some("1");
        rows.push(OutlineGroup {
            index,
            level,
            hidden,
            collapsed,
        });
    }
    let mut cols = Vec::new();
    for capture in col_re.find_iter(&sheet_xml) {
        let tag = capture.as_str();
        let Some(level) = tag_attribute(tag, "outlineLevel").and_then(|v| v.parse::<u8>().ok())
        else {
            continue;
        };
        let min = tag_attribute(tag, "min").unwrap_or_default();
        let max = tag_attribute(tag, "max").unwrap_or_default();
        let index = if min == max {
            min
        } else {
            format!("{min}:{max}")
        };
        let hidden = tag_attribute(tag, "hidden").as_deref() == Some("1");
        let collapsed = tag_attribute(tag, "collapsed").as_deref() == Some("1");
        cols.push(OutlineGroup {
            index,
            level,
            hidden,
            collapsed,
        });
    }
    Ok(OutlineInfo { rows, cols })
}

/// Header/footer texts read back from `<headerFooter>`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderFooterInfo {
    pub odd_header: Option<String>,
    pub odd_footer: Option<String>,
    pub even_header: Option<String>,
    pub even_footer: Option<String>,
    pub first_header: Option<String>,
    pub first_footer: Option<String>,
}

/// Read header and footer texts for one worksheet.
pub fn xlsx_header_footer(input: &Path, sheet: Option<&str>) -> std::io::Result<HeaderFooterInfo> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let block = sheet_xml
        .find("<headerFooter")
        .map(|start| {
            let tail = &sheet_xml[start..];
            tail.find("</headerFooter>")
                .map(|end| &tail[..end])
                .unwrap_or(tail)
        })
        .unwrap_or("");
    Ok(HeaderFooterInfo {
        odd_header: inner_text(block, "oddHeader"),
        odd_footer: inner_text(block, "oddFooter"),
        even_header: inner_text(block, "evenHeader"),
        even_footer: inner_text(block, "evenFooter"),
        first_header: inner_text(block, "firstHeader"),
        first_footer: inner_text(block, "firstFooter"),
    })
}

/// Print area (from `definedName`) and page margins read back from an xlsx sheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrintLayout {
    pub print_area: Option<String>,
    pub margins: Option<PageMargins>,
}

/// Read the print area and page margins for one worksheet.
pub fn xlsx_print_layout(input: &Path, sheet: Option<&str>) -> std::io::Result<PrintLayout> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let index = sheets
        .iter()
        .position(|entry| entry.name == selected.name)
        .unwrap_or(0);
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let print_area = print_area_from_workbook(&workbook, index);
    Ok(PrintLayout {
        print_area,
        margins: parse_page_margins(&sheet_xml),
    })
}

fn print_area_from_workbook(workbook: &str, sheet_index: usize) -> Option<String> {
    let mut rest = workbook;
    while let Some(start) = rest.find("<definedName ") {
        let tail = &rest[start..];
        let open = tail.find('>')?;
        let tag = &tail[..=open];
        if tag_attribute(tag, "name").as_deref() == Some("_xlnm.Print_Area")
            && tag_attribute(tag, "localSheetId")
                .and_then(|value| value.parse::<usize>().ok())
                .map(|id| id == sheet_index)
                .unwrap_or(true)
        {
            let end = tail[open + 1..].find("</definedName>")? + open + 1;
            return Some(xml_unescape(&tail[open + 1..end]).trim().to_string());
        }
        rest = &tail[open + 1..];
    }
    None
}

fn parse_page_margins(sheet_xml: &str) -> Option<PageMargins> {
    let start = sheet_xml.find("<pageMargins ")?;
    let tail = &sheet_xml[start..];
    let open = tail.find('>')?;
    let tag = &tail[..=open];
    let value = |name: &str| tag_attribute(tag, name).and_then(|value| value.parse::<f64>().ok());
    Some(PageMargins {
        left: value("left")?,
        right: value("right")?,
        top: value("top")?,
        bottom: value("bottom")?,
        header: value("header").unwrap_or(0.0),
        footer: value("footer").unwrap_or(0.0),
    })
}

/// Print/page setup settings read back from `<pageSetup>`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageSetupInfo {
    pub orientation: Option<String>,
    pub paper_size: Option<u32>,
    pub fit_to_width: Option<u32>,
    pub fit_to_height: Option<u32>,
    pub scale: Option<u32>,
}

/// Read `<pageSetup>` for one worksheet.
pub fn xlsx_page_setup(input: &Path, sheet: Option<&str>) -> std::io::Result<PageSetupInfo> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_page_setup(&sheet_xml))
}

fn parse_page_setup(sheet_xml: &str) -> PageSetupInfo {
    let Some(start) = sheet_xml.find("<pageSetup ") else {
        return PageSetupInfo::default();
    };
    let tail = &sheet_xml[start..];
    let Some(open) = tail.find('>') else {
        return PageSetupInfo::default();
    };
    let tag = &tail[..=open];
    PageSetupInfo {
        orientation: tag_attribute(tag, "orientation"),
        paper_size: tag_attribute(tag, "paperSize").and_then(|value| value.parse().ok()),
        fit_to_width: tag_attribute(tag, "fitToWidth").and_then(|value| value.parse().ok()),
        fit_to_height: tag_attribute(tag, "fitToHeight").and_then(|value| value.parse().ok()),
        scale: tag_attribute(tag, "scale").and_then(|value| value.parse().ok()),
    }
}

/// One worksheet data validation read back from an xlsx file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataValidationInfo {
    pub sheet: String,
    /// Excel column letters taken from the sqref, e.g. "B".
    pub column: String,
    /// Full sqref range, e.g. "B2:B100".
    pub range: String,
    pub kind: String,
    pub operator: String,
    pub formula1: Option<String>,
    pub formula2: Option<String>,
    pub allow_blank: bool,
    pub prompt_title: Option<String>,
    pub prompt_message: Option<String>,
    pub error_title: Option<String>,
    pub error_message: Option<String>,
    pub error_style: Option<String>,
}

/// Read data validations for one worksheet, defaulting to the first sheet.
pub fn xlsx_data_validations(
    input: &Path,
    sheet: Option<&str>,
) -> std::io::Result<Vec<DataValidationInfo>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(parse_data_validations(&sheet_xml, &selected.name))
}

fn parse_data_validations(sheet_xml: &str, sheet: &str) -> Vec<DataValidationInfo> {
    let mut out = Vec::new();
    let mut rest = sheet_xml;
    while let Some(start) = rest.find("<dataValidation ") {
        let tail = &rest[start..];
        let Some(tag_end) = tail.find('>') else {
            break;
        };
        let tag = &tail[..=tag_end];
        let body_start = tag_end + 1;
        let (body, next) = if tag.ends_with("/>") {
            ("", body_start)
        } else {
            match tail[body_start..].find("</dataValidation>") {
                Some(close) => (
                    &tail[body_start..body_start + close],
                    body_start + close + "</dataValidation>".len(),
                ),
                None => (&tail[body_start..], tail.len()),
            }
        };
        let sqref = tag_attribute(tag, "sqref").unwrap_or_default();
        let column: String = sqref
            .chars()
            .take_while(|ch| ch.is_ascii_alphabetic())
            .collect();
        out.push(DataValidationInfo {
            sheet: sheet.to_string(),
            column,
            range: sqref.clone(),
            kind: tag_attribute(tag, "type").unwrap_or_else(|| "none".to_string()),
            operator: tag_attribute(tag, "operator").unwrap_or_else(|| "between".to_string()),
            formula1: element_text(body, "formula1"),
            formula2: element_text(body, "formula2"),
            allow_blank: tag_attribute(tag, "allowBlank").as_deref() != Some("0"),
            prompt_title: tag_attribute(tag, "promptTitle").map(|v| xml_unescape(&v)),
            prompt_message: tag_attribute(tag, "prompt").map(|v| xml_unescape(&v)),
            error_title: tag_attribute(tag, "errorTitle").map(|v| xml_unescape(&v)),
            error_message: tag_attribute(tag, "error").map(|v| xml_unescape(&v)),
            error_style: tag_attribute(tag, "errorStyle"),
        });
        rest = &tail[next..];
    }
    out
}

fn tag_attribute(tag: &str, name: &str) -> Option<String> {
    let needle = format!(" {name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn element_text(body: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = body.find(&open)? + open.len();
    let end = body[start..].find(&close)? + start;
    Some(xml_unescape(&body[start..end]))
}

fn xml_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && !matches!(c, '\t' | '\n' | '\r') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn xml_attr(value: &str) -> String {
    xml_text(value)
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn output_path_for(input: &Path) -> PathBuf {
    input.with_extension("xlsx")
}

/// Read one CSV file into an in-memory worksheet, for multi-sheet workbooks.
pub fn read_csv_sheet(path: &Path, delimiter: Delimiter) -> std::io::Result<Sheet> {
    let reader = open_decoded(path)?;
    let mut records = crate::csv_reader::RecordReader::new(
        BufReader::with_capacity(4 * 1024 * 1024, reader),
        4 * 1024 * 1024,
    );
    let mut record = Vec::new();
    if !records.next_record(&mut record)? {
        return Err(invalid("xlsx sheet source has no header"));
    }
    let headers = crate::csv_reader::parse_csv_record(
        String::from_utf8_lossy(&record).trim_end_matches(['\n', '\r']),
        delimiter.byte(),
    );
    if headers.is_empty() {
        return Err(invalid("xlsx sheet source has an empty header"));
    }
    let mut rows = Vec::new();
    while records.next_record(&mut record)? {
        let cells = crate::csv_reader::parse_csv_record(
            String::from_utf8_lossy(&record).trim_end_matches(['\n', '\r']),
            delimiter.byte(),
        );
        if cells.iter().all(|cell| cell.is_empty()) {
            continue;
        }
        rows.push(cells);
        if rows.len() as u64 > MAX_DATA_ROWS {
            return Err(invalid(&format!(
                "xlsx supports at most {MAX_DATA_ROWS} data rows in one sheet"
            )));
        }
    }
    Ok(Sheet {
        name: workbook_sheet_name(path),
        headers,
        rows,
    })
}

fn sheet_password_hash(password: &str) -> String {
    let mut hash: u16 = 0;
    for (index, byte) in password.bytes().enumerate() {
        let shift = (index + 1) as u32;
        let value = (byte as u32) << shift;
        let rotated = value >> 15;
        let value = value & 0x7fff;
        hash ^= (value | rotated) as u16;
    }
    hash ^= password.len() as u16;
    hash ^= 0xCE4B;
    format!("{hash:04X}")
}

fn sheet_columns_xml(headers: &[String], rows: &[Vec<String>], widths: &[(String, f64)]) -> String {
    let mut xml = String::from("<cols>");
    for (index, header) in headers.iter().enumerate() {
        let wider = rows
            .iter()
            .take(20)
            .filter_map(|row| row.get(index))
            .map(|cell| cell.chars().count())
            .max()
            .unwrap_or(0);
        let width = widths
            .iter()
            .find(|(name, _)| name == header)
            .map(|(_, width)| *width)
            .unwrap_or_else(|| header.chars().count().max(wider) as f64)
            .clamp(0.5, 255.0);
        xml.push_str(&format!(
            "<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>",
            index + 1,
            index + 1,
            width
        ));
    }
    xml.push_str("</cols>");
    xml
}

fn select_sheet<'a>(sheets: &'a [SheetRef], sheet: Option<&str>) -> std::io::Result<&'a SheetRef> {
    if let Some(name) = sheet {
        return sheets
            .iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| invalid(&format!("xlsx has no sheet named {name:?}")));
    }
    sheets
        .iter()
        .find(|entry| !entry.hidden)
        .or_else(|| sheets.first())
        .ok_or_else(|| invalid("xlsx has no worksheets"))
}

/// Read one worksheet from an `.xlsx`/`.xlsm` workbook into a CSV file.
///
/// The reader understands a small, common subset: shared strings, inline
fn write_atomically<F>(output: &std::path::Path, write: F) -> std::io::Result<()>
where
    F: FnOnce(&mut std::io::BufWriter<std::fs::File>) -> std::io::Result<()>,
{
    use std::io::Write as _;
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = output
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("xlsx-output");
    let temp = output.with_file_name(format!(".{name}.{}.{}.tmp", std::process::id(), sequence));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let mut writer = std::io::BufWriter::new(file);
    let result = write(&mut writer).and_then(|()| writer.flush());
    drop(writer);
    if result.is_ok() {
        if let Err(error) = std::fs::rename(&temp, output) {
            std::fs::remove_file(&temp).ok();
            return Err(error);
        }
        Ok(())
    } else {
        std::fs::remove_file(&temp).ok();
        result
    }
}

fn table_from_rows(
    rows: Vec<(u64, Vec<String>)>,
    max_rows: u64,
) -> std::io::Result<Vec<Vec<String>>> {
    let mut table: Vec<Vec<String>> = Vec::new();
    for (row_number, cells) in rows {
        if row_number == 0 || cells.iter().all(|cell| cell.is_empty()) {
            continue;
        }
        table.push(cells);
        if table.len() as u64 > max_rows + 1 {
            return Err(invalid(&format!(
                "xlsx supports at most {max_rows} data rows in one sheet"
            )));
        }
    }
    if table.is_empty() {
        return Err(invalid("xlsx worksheet has no non-empty rows"));
    }
    Ok(table)
}

/// strings, cached formula values, booleans, numbers and date styles (built-in
/// IDs plus custom `numFmt` codes; 1904 date-system workbooks are honored;
/// dates are `YYYY-MM-DD`, date-times
/// `YYYY-MM-DDTHH:MM:SS`, time-only cells `HH:MM:SS`). Merged cells are not expanded: only
/// the stored top-left value is emitted. A formula cell with no cached value is
/// an error rather than an invented empty cell, and shared-string indices are
/// validated. Charts and comments are ignored.
pub fn xlsx_sheet_names(input: &Path) -> std::io::Result<Vec<String>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    Ok(sheets.into_iter().map(|sheet| sheet.name).collect())
}

/// One sheet's name paired with its protection flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetProtectionEntry {
    pub name: String,
    pub protection: SheetProtection,
}

/// Worksheet protection flags read back from an xlsx sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetProtection {
    pub protected: bool,
    pub objects_locked: bool,
    pub scenarios_locked: bool,
    pub password_protected: bool,
}

/// Report the protection flags of the selected sheet.
pub fn xlsx_sheet_protection(
    input: &Path,
    sheet: Option<&str>,
) -> std::io::Result<SheetProtection> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    Ok(protection_from_xml(&sheet_xml))
}

fn protection_from_xml(sheet_xml: &str) -> SheetProtection {
    let Some(start) = sheet_xml.find("<sheetProtection") else {
        return SheetProtection {
            protected: false,
            objects_locked: false,
            scenarios_locked: false,
            password_protected: false,
        };
    };
    let tail = &sheet_xml[start..];
    let tag = tail.split("/>").next().unwrap_or(tail);
    SheetProtection {
        protected: true,
        objects_locked: !tag.contains("objects=\"0\""),
        scenarios_locked: !tag.contains("scenarios=\"0\""),
        password_protected: tag.contains("password=\""),
    }
}

/// Read protection flags for every worksheet in workbook order.
pub fn xlsx_protection_map(input: &Path) -> std::io::Result<Vec<SheetProtectionEntry>> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {error}"),
        )
    })?;
    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let mut out = Vec::with_capacity(sheets.len());
    for sheet in &sheets {
        let target = relationship_target(&rels, &sheet.rid)
            .or_else(|| (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string()))
            .ok_or_else(|| {
                invalid(&format!(
                    "xlsx sheet {:?} has no relationship target",
                    sheet.name
                ))
            })?;
        let normalized = if let Some(stripped) = target.strip_prefix('/') {
            stripped.to_string()
        } else if target.starts_with("xl/") {
            target
        } else {
            format!("xl/{}", target.trim_start_matches("./"))
        };
        let sheet_xml = read_entry(&mut archive, &normalized)?;
        out.push(SheetProtectionEntry {
            name: sheet.name.clone(),
            protection: protection_from_xml(&sheet_xml),
        });
    }
    Ok(out)
}

/// Report whether the selected sheet carries Excel worksheet protection.
pub fn xlsx_sheet_is_protected(input: &Path, sheet: Option<&str>) -> std::io::Result<bool> {
    Ok(xlsx_sheet_protection(input, sheet)?.protected)
}

pub fn read_xlsx_to_csv(input: &Path, output: &Path, sheet: Option<&str>) -> std::io::Result<()> {
    let file = std::fs::File::open(input)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a zip/xlsx: {e}"),
        )
    })?;

    let workbook = read_entry(&mut archive, "xl/workbook.xml")?;
    let rels = read_entry(&mut archive, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let sheets = workbook_sheets(&workbook);
    if sheets.is_empty() {
        return Err(invalid("xlsx has no worksheets"));
    }
    let selected = select_sheet(&sheets, sheet)?;
    let target = relationship_target(&rels, &selected.rid)
        .or_else(|| {
            // Some producers omit the relationship; one-sheet workbooks still work.
            (sheets.len() == 1).then(|| "xl/worksheets/sheet1.xml".to_string())
        })
        .ok_or_else(|| {
            invalid(&format!(
                "xlsx sheet {:?} has no relationship target",
                selected.name
            ))
        })?;
    let normalized = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else if target.starts_with("xl/") {
        target.clone()
    } else {
        format!("xl/{}", target.trim_start_matches("./"))
    };
    let shared = read_entry(&mut archive, "xl/sharedStrings.xml").unwrap_or_default();
    let shared = shared_strings(&shared);
    let styles = read_entry(&mut archive, "xl/styles.xml").unwrap_or_default();
    let date_styles = date_style_map(&styles);

    let date1904 = workbook.contains("date1904=\"1\"") || workbook.contains("date1904=\"true\"");
    let (stream_width, ordered) =
        stream_zip_width(&mut archive, &normalized, &shared, &date_styles, date1904)?;
    if ordered && stream_width > 0 {
        return write_zip_stream(
            &mut archive,
            &normalized,
            output,
            &shared,
            &date_styles,
            date1904,
            stream_width,
        );
    }
    let sheet_xml = read_entry(&mut archive, &normalized)?;
    let rows = sheet_rows_with_date_system(&sheet_xml, &shared, &date_styles, date1904)?;
    if rows.is_empty() {
        return Err(invalid("xlsx worksheet has no rows"));
    }
    let table = table_from_rows(rows, MAX_DATA_ROWS)?;

    let width = table.iter().map(|row| row.len()).max().unwrap_or(0);
    if width == 0 {
        return Err(invalid("xlsx worksheet is empty"));
    }
    write_atomically(output, |writer| {
        let mut padded: Vec<&str> = Vec::with_capacity(width);
        for row in &table {
            padded.clear();
            for index in 0..width {
                padded.push(row.get(index).map(String::as_str).unwrap_or(""));
            }
            writer.write_all(crate::csv_reader::join_csv_line(&padded, b',').as_bytes())?;
        }
        Ok(())
    })
}

#[derive(Clone)]
struct SheetRef {
    name: String,
    rid: String,
    hidden: bool,
}

fn read_entry<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> std::io::Result<String> {
    let mut entry = archive.by_name(name).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("xlsx missing {name}: {e}"),
        )
    })?;
    let mut text = String::new();
    entry.read_to_string(&mut text)?;
    Ok(text)
}

fn workbook_sheets(xml: &str) -> Vec<SheetRef> {
    let sheet_re = Regex::new(r#"<sheet\b([^>]*?)(?:/>|>)"#).unwrap();
    let mut out = Vec::new();
    for captures in sheet_re.captures_iter(xml) {
        let attrs = &captures[1];
        let Some(name) = attr(attrs, "name") else {
            continue;
        };
        let Some(rid) = attr(attrs, "r:id") else {
            continue;
        };
        let hidden = attr(attrs, "state")
            .map(|state| state == "hidden" || state == "veryHidden")
            .unwrap_or(false);
        out.push(SheetRef {
            name: xml_unescape(&name),
            rid: rid.to_string(),
            hidden,
        });
    }
    out
}

fn relationship_target(rels: &str, rid: &str) -> Option<String> {
    let rel_re = Regex::new(r#"<Relationship\b([^>]*?)/?>"#).unwrap();
    for captures in rel_re.captures_iter(rels) {
        let attrs = &captures[1];
        if attr(attrs, "Id").as_deref() != Some(rid) {
            continue;
        }
        if let Some(target) = attr(attrs, "Target") {
            return Some(target);
        }
    }
    None
}

fn shared_strings(xml: &str) -> Vec<String> {
    let si_re = Regex::new(r#"(?s)<si\b[^>]*>(.*?)</si>"#).unwrap();
    let t_re = Regex::new(r#"(?s)<t\b[^>]*>(.*?)</t>"#).unwrap();
    si_re
        .captures_iter(xml)
        .map(|captures| {
            let mut text = String::new();
            for run in t_re.captures_iter(&captures[1]) {
                text.push_str(&xml_unescape(&run[1]));
            }
            text
        })
        .collect()
}

fn find_tag(xml: &str, from: usize, tag: &str) -> Option<usize> {
    let mut cursor = from;
    while let Some(offset) = xml[cursor..].find(tag) {
        let start = cursor + offset;
        let after = start + tag.len();
        let next = xml[after..].chars().next();
        if next
            .map(|c| c == '>' || c == '/' || c.is_ascii_whitespace())
            .unwrap_or(false)
        {
            return Some(start);
        }
        cursor = after;
    }
    None
}

fn stream_zip_width<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    entry_name: &str,
    shared: &[String],
    date_styles: &[bool],
    date1904: bool,
) -> std::io::Result<(usize, bool)> {
    let mut entry = archive
        .by_name(entry_name)
        .map_err(|error| invalid(&format!("xlsx missing {entry_name}: {error}")))?;
    let mut width = 0usize;
    let mut previous = 0u64;
    let mut ordered = true;
    let mut rows = 0u64;
    for_each_zip_row(&mut entry, |fragment| {
        let (row, cells) = row_from_fragment(fragment, shared, date_styles, date1904)?;
        rows += 1;
        if rows > MAX_SHEET_ROWS {
            return Err(invalid(&format!(
                "xlsx supports at most {MAX_SHEET_ROWS} sheet rows including the header"
            )));
        }
        if row < previous {
            ordered = false;
        }
        previous = row;
        if row != 0 && !cells.iter().all(|cell| cell.is_empty()) {
            width = width.max(cells.len());
        }
        Ok(())
    })?;
    Ok((width, ordered))
}

fn write_zip_stream<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    entry_name: &str,
    output: &Path,
    shared: &[String],
    date_styles: &[bool],
    date1904: bool,
    width: usize,
) -> std::io::Result<()> {
    let mut entry = archive
        .by_name(entry_name)
        .map_err(|error| invalid(&format!("xlsx missing {entry_name}: {error}")))?;
    write_atomically(output, |writer| {
        let mut line = String::new();
        let mut wrote = false;
        let mut rows = 0u64;
        for_each_zip_row(&mut entry, |fragment| {
            let (row, cells) = row_from_fragment(fragment, shared, date_styles, date1904)?;
            rows += 1;
            if rows > MAX_SHEET_ROWS {
                return Err(invalid(&format!(
                    "xlsx supports at most {MAX_SHEET_ROWS} sheet rows including the header"
                )));
            }
            if row == 0 || cells.iter().all(|cell| cell.is_empty()) {
                return Ok(());
            }
            line.clear();
            for index in 0..width {
                if index > 0 {
                    line.push(',');
                }
                crate::csv_reader::push_csv_field(
                    &mut line,
                    cells.get(index).map(String::as_str).unwrap_or(""),
                    b',',
                );
            }
            line.push('\n');
            writer.write_all(line.as_bytes())?;
            wrote = true;
            Ok(())
        })?;
        if !wrote {
            return Err(invalid("xlsx worksheet has no non-empty rows"));
        }
        Ok(())
    })
}

fn find_bytes(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from >= haystack.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|offset| from + offset)
}

fn find_row_tag_start(buf: &[u8], from: usize) -> Option<usize> {
    let mut cursor = from;
    while cursor + 4 <= buf.len() {
        if &buf[cursor..cursor + 4] == b"<row" {
            let next = buf.get(cursor + 4).copied();
            if next
                .map(|byte| byte == b'>' || byte == b'/' || byte.is_ascii_whitespace())
                .unwrap_or(false)
            {
                return Some(cursor);
            }
        }
        cursor += 1;
    }
    None
}

fn for_each_zip_row<R: Read, F>(mut reader: R, mut callback: F) -> std::io::Result<()>
where
    F: FnMut(&str) -> std::io::Result<()>,
{
    let mut buffer: Vec<u8> = Vec::new();
    let mut search = 0usize;
    loop {
        if let Some(start) = find_row_tag_start(&buffer, search) {
            let Some(open_offset) = buffer[start..].iter().position(|byte| *byte == b'>') else {
                // Read more; the opening tag is split across a chunk.
                buffer.extend_from_slice(&read_chunk(&mut reader)?);
                continue;
            };
            let open_end = start + open_offset;
            let self_closing = buffer[start + 4..open_end]
                .iter()
                .rev()
                .find(|byte| !byte.is_ascii_whitespace())
                .is_some_and(|byte| *byte == b'/');
            let end = if self_closing {
                open_end + 1
            } else {
                let Some(close_offset) = find_bytes(&buffer, b"</row>", open_end + 1) else {
                    buffer.extend_from_slice(&read_chunk(&mut reader)?);
                    continue;
                };
                close_offset + 6
            };
            let fragment = std::str::from_utf8(&buffer[start..end])
                .map_err(|_| invalid("xlsx worksheet is not valid UTF-8"))?;
            callback(fragment)?;
            search = end;
            continue;
        }
        if search > 0 {
            buffer.drain(..search);
            search = 0;
        }
        let chunk = read_chunk(&mut reader)?;
        if chunk.is_empty() {
            break;
        }
        buffer.extend_from_slice(&chunk);
    }
    Ok(())
}

fn read_chunk<R: Read>(reader: &mut R) -> std::io::Result<Vec<u8>> {
    let mut chunk = vec![0u8; 64 * 1024];
    let read = reader.read(&mut chunk)?;
    chunk.truncate(read);
    Ok(chunk)
}

fn row_from_fragment(
    fragment: &str,
    shared: &[String],
    date_styles: &[bool],
    date1904: bool,
) -> std::io::Result<(u64, Vec<String>)> {
    let rows = sheet_rows_with_date_system(fragment, shared, date_styles, date1904)?;
    rows.into_iter()
        .next()
        .ok_or_else(|| invalid("xlsx worksheet row is empty"))
}

#[cfg(test)]
fn sheet_rows(
    xml: &str,
    shared: &[String],
    date_styles: &[bool],
) -> std::io::Result<Vec<(u64, Vec<String>)>> {
    sheet_rows_with_limit(xml, shared, date_styles, MAX_SHEET_ROWS)
}

fn sheet_rows_with_date_system(
    xml: &str,
    shared: &[String],
    date_styles: &[bool],
    date1904: bool,
) -> std::io::Result<Vec<(u64, Vec<String>)>> {
    sheet_rows_with_limit_system(xml, shared, date_styles, date1904, MAX_SHEET_ROWS)
}

#[cfg(test)]
fn sheet_rows_with_limit(
    xml: &str,
    shared: &[String],
    date_styles: &[bool],
    max_sheet_rows: u64,
) -> std::io::Result<Vec<(u64, Vec<String>)>> {
    sheet_rows_with_limit_system(xml, shared, date_styles, false, max_sheet_rows)
}

fn for_each_sheet_row<F>(
    xml: &str,
    shared: &[String],
    date_styles: &[bool],
    date1904: bool,
    max_sheet_rows: u64,
    mut callback: F,
) -> std::io::Result<()>
where
    F: FnMut(u64, &[String]) -> std::io::Result<()>,
{
    let mut cursor = 0;
    let mut rows = 0u64;
    let mut cells: Vec<String> = Vec::new();
    while let Some(row_start) = find_tag(xml, cursor, "<row") {
        let Some(open_end) = xml[row_start..].find('>').map(|i| row_start + i) else {
            break;
        };
        let attrs = &xml[row_start + 4..open_end];
        let self_closing = attrs.trim_end().ends_with('/');
        let row_attrs = attrs.trim_end_matches('/').trim_end();
        let body_start = open_end + 1;
        let (body, next) = if self_closing {
            ("", body_start)
        } else {
            match xml[body_start..].find("</row>") {
                Some(close) => (&xml[body_start..body_start + close], body_start + close + 6),
                None => (&xml[body_start..], xml.len()),
            }
        };
        let row: u64 = match attr_ref(row_attrs, "r") {
            Some(value) => value
                .parse()
                .map_err(|_| invalid(&format!("row reference {value:?} is invalid")))?,
            None => rows + 1,
        };
        if row == 0 {
            return Err(invalid("row reference 0 is invalid"));
        }
        if row > MAX_SHEET_ROWS {
            return Err(invalid(&format!(
                "row {row} is beyond Excel's {MAX_SHEET_ROWS} row limit"
            )));
        }
        for cell in &mut cells {
            cell.clear();
        }
        let mut row_width = 0usize;
        let mut cell_cursor = 0;
        while let Some(cell_start) = find_tag(body, cell_cursor, "<c") {
            let Some(cell_open_end) = body[cell_start..].find('>').map(|i| cell_start + i) else {
                break;
            };
            let attrs = &body[cell_start + 2..cell_open_end];
            let self_closing = attrs.trim_end().ends_with('/');
            let attrs = attrs.trim_end_matches('/').trim_end();
            let cell_body_start = cell_open_end + 1;
            let (cell_body, next) = if self_closing {
                ("", cell_body_start)
            } else {
                match body[cell_body_start..].find("</c>") {
                    Some(close) => (
                        &body[cell_body_start..cell_body_start + close],
                        cell_body_start + close + 4,
                    ),
                    None => (&body[cell_body_start..], body.len()),
                }
            };
            let reference = attr_ref(attrs, "r").unwrap_or_default();
            let (column, reference_row) = if reference.is_empty() {
                (row_width, row)
            } else {
                let (column, row_number) = cell_reference_parts(reference)
                    .ok_or_else(|| invalid(&format!("cell reference {reference:?} is invalid")))?;
                (column, row_number)
            };
            if reference_row != row {
                return Err(invalid(&format!(
                    "cell {reference} does not belong to row {row}"
                )));
            }
            if column >= MAX_COLUMNS {
                return Err(invalid(&format!(
                    "cell {reference} is beyond Excel's {MAX_COLUMNS} column limit"
                )));
            }
            while cells.len() <= column {
                cells.push(String::new());
            }
            cell_value_into(
                attrs,
                cell_body,
                shared,
                date_styles,
                date1904,
                &mut cells[column],
            )?;
            row_width = row_width.max(column + 1);
            cell_cursor = next;
        }
        callback(row, &cells[..row_width])?;
        rows += 1;
        if rows > max_sheet_rows {
            return Err(invalid(&format!(
                "xlsx supports at most {} sheet rows including the header",
                max_sheet_rows
            )));
        }
        cursor = next;
    }
    Ok(())
}

fn sheet_rows_with_limit_system(
    xml: &str,
    shared: &[String],
    date_styles: &[bool],
    date1904: bool,
    max_sheet_rows: u64,
) -> std::io::Result<Vec<(u64, Vec<String>)>> {
    let mut out = Vec::new();
    for_each_sheet_row(
        xml,
        shared,
        date_styles,
        date1904,
        max_sheet_rows,
        |row, cells| {
            out.push((row, cells.to_vec()));
            Ok(())
        },
    )?;
    out.sort_by_key(|(row, _)| *row);
    Ok(out)
}

fn cell_reference_parts(reference: &str) -> Option<(usize, u64)> {
    let mut column = 0usize;
    let mut letters = 0;
    let mut rest = reference;
    for (index, byte) in reference.bytes().enumerate() {
        if byte.is_ascii_alphabetic() {
            column = column * 26 + (byte.to_ascii_uppercase() - b'A' + 1) as usize;
            letters += 1;
        } else {
            rest = &reference[index..];
            break;
        }
    }
    if letters == 0 || rest.is_empty() || !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let row = rest.parse::<u64>().ok()?;
    (row > 0).then_some((column.saturating_sub(1), row))
}

fn cell_value_into(
    attrs: &str,
    body: &str,
    shared: &[String],
    date_styles: &[bool],
    date1904: bool,
    out: &mut String,
) -> std::io::Result<()> {
    out.clear();
    let reference = attr_ref(attrs, "r").unwrap_or_default();
    if body.contains("<f") && !body.contains("<v") {
        return Err(invalid(&format!(
            "formula cell {reference} has no cached value; open it in Excel once or export values first"
        )));
    }
    let kind = attr_ref(attrs, "t").unwrap_or_default();
    match kind {
        "inlineStr" => {
            inline_string_into(body, out);
            Ok(())
        }
        "s" => {
            let index = v_text_ref(body)
                .and_then(|value| value.trim().parse::<usize>().ok())
                .ok_or_else(|| invalid(&format!("shared string cell {reference} has no index")))?;
            match shared.get(index) {
                Some(value) => {
                    out.push_str(value);
                    Ok(())
                }
                None => Err(invalid(&format!(
                    "shared string cell {reference} points at missing index {index}"
                ))),
            }
        }
        "str" => {
            if let Some(value) = v_text_ref(body) {
                xml_unescape_into(out, value.trim());
            }
            Ok(())
        }
        "b" => {
            out.push_str(if v_text_ref(body).map(|value| value.trim()) == Some("1") {
                "true"
            } else {
                "false"
            });
            Ok(())
        }
        _ => {
            if let Some(value) = v_text_ref(body) {
                xml_unescape_into(out, value.trim());
            }
            let style = attr_ref(attrs, "s")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0);
            if date_styles.get(style).copied().unwrap_or(false) {
                if let Ok(serial) = out.parse::<f64>() {
                    if let Some(date) = serial_to_date_with_system(serial, date1904) {
                        out.clear();
                        out.push_str(&date);
                    }
                }
            }
            Ok(())
        }
    }
}

fn attr_ref<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let mut search = 0;
    while let Some(offset) = attrs[search..].find(name) {
        let start = search + offset;
        let after_name = start + name.len();
        let before_ok = attrs[..start]
            .chars()
            .next_back()
            .map(|c| c.is_ascii_whitespace())
            .unwrap_or(true);
        let after_char = attrs[after_name..].chars().next();
        if !before_ok
            || !after_char
                .map(|c| c == '=' || c.is_ascii_whitespace())
                .unwrap_or(false)
        {
            search = after_name;
            continue;
        }
        let rest = attrs[after_name..].trim_start();
        let Some(value) = rest.strip_prefix('=') else {
            search = after_name;
            continue;
        };
        let value = value.trim_start();
        let quote = value.chars().next()?;
        if quote != '"' && quote != '\'' {
            search = after_name;
            continue;
        }
        let value = &value[1..];
        return value.find(quote).map(|end| &value[..end]);
    }
    None
}

fn attr(attrs: &str, name: &str) -> Option<String> {
    attr_ref(attrs, name).map(xml_unescape)
}

fn inline_string_into(body: &str, out: &mut String) {
    static IS_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static T_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let is_re = IS_RE.get_or_init(|| Regex::new(r#"(?s)<is\b[^>]*>(.*?)</is>"#).unwrap());
    let t_re = T_RE.get_or_init(|| Regex::new(r#"(?s)<t\b[^>]*>(.*?)</t>"#).unwrap());
    let Some(is) = is_re.captures(body) else {
        return;
    };
    for run in t_re.captures_iter(&is[1]) {
        xml_unescape_into(out, &run[1]);
    }
}

fn v_text_ref(body: &str) -> Option<&str> {
    let start = body.find("<v>")? + 3;
    let end = body[start..].find("</v>")?;
    Some(body[start..start + end].trim())
}

fn xml_unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    xml_unescape_into(&mut out, value);
    out
}

fn xml_unescape_into(out: &mut String, value: &str) {
    let mut rest = value;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        let tail = &rest[index..];
        let Some(semicolon) = tail.find(';') else {
            out.push_str(tail);
            return;
        };
        let entity = &tail[..semicolon + 1];
        match entity {
            "&amp;" => out.push('&'),
            "&lt;" => out.push('<'),
            "&gt;" => out.push('>'),
            "&quot;" => out.push('"'),
            "&apos;" => out.push('\''),
            other if other.starts_with("&#x") || other.starts_with("&#X") => {
                if let Some(character) =
                    char::from_u32(u32::from_str_radix(&other[3..other.len() - 1], 16).unwrap_or(0))
                {
                    out.push(character);
                }
            }
            other if other.starts_with("&#") => {
                if let Some(character) =
                    char::from_u32(other[2..other.len() - 1].parse().unwrap_or(0))
                {
                    out.push(character);
                }
            }
            _ => {}
        }
        rest = &tail[semicolon + 1..];
    }
    out.push_str(rest);
}

fn invalid(message: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "csvx_xlsx_{}_{}_{name}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn read_zip(path: &Path, name: &str) -> String {
        let file = std::fs::File::open(path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut entry = archive.by_name(name).unwrap();
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        text
    }

    #[test]
    fn writes_a_streamed_single_sheet_workbook() {
        let dir = std::env::temp_dir().join(format!("csvx_xlsx_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("orders.csv");
        let output = dir.join("orders.xlsx");
        std::fs::write(
            &input,
            "id,amount,flag,note\n1,12.5,true,a&b\n2,007,false,\"<x>\"\n",
        )
        .unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx(&input, &output, Delimiter::Comma, &tx).unwrap();
        assert!(output.exists());
        for name in [
            "[Content_Types].xml",
            "xl/workbook.xml",
            "xl/worksheets/sheet1.xml",
            "xl/styles.xml",
        ] {
            let text = read_zip(&output, name);
            assert!(!text.is_empty(), "{name}");
            assert!(text.starts_with("<?xml"), "{name}: {text}");
        }
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("xml:space=\"preserve\""), "{sheet}");
        assert!(sheet.contains("<v>12.5</v>"), "{sheet}");
        assert!(
            sheet.contains("<t xml:space=\"preserve\">007</t>"),
            "{sheet}"
        );
        assert!(sheet.contains("a&amp;b"), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn iso_dates_are_written_as_excel_date_cells() {
        assert_eq!(date_serial("2024-01-01"), Some(45_292));
        assert_eq!(date_serial("2024-02-30"), None);
        assert_eq!(date_serial("not-a-date"), None);
        assert_eq!(time_serial("12:00"), Some(0.5));
        assert_eq!(time_serial("06:30:15"), Some(23_415.0 / 86_400.0));
        assert_eq!(time_serial("24:00"), None);
        assert_eq!(time_serial("12:60"), None);
        assert_eq!(datetime_serial("2024-01-01T12:00:00"), Some(45_292.5));
        assert_eq!(
            datetime_serial("2024-01-01 06:30:15"),
            Some(45_292.0 + 23_415.0 / 86_400.0)
        );
        assert_eq!(datetime_serial("2024-01-01T24:00:00"), None);
        assert_eq!(datetime_serial("2024-01-01"), None);
        let dir = std::env::temp_dir().join(format!("csvx_xlsx_date_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("dates.csv");
        let output = dir.join("dates.xlsx");
        std::fs::write(&input, "day,value\n2024-01-01,7\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx(&input, &output, Delimiter::Comma, &tx).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("s=\"2\""), "{sheet}");
        assert!(sheet.contains("<v>45292</v>"), "{sheet}");
        let back = dir.join("dates-back.csv");
        read_xlsx_to_csv(&output, &back, None).unwrap();
        assert_eq!(
            std::fs::read_to_string(&back).unwrap(),
            "day,value\n2024-01-01,7\n"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn conditional_rules_write_excel_cell_is_rules() {
        let dir = std::env::temp_dir().join(format!("csvx_xlsx_cf_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("cf.csv");
        let output = dir.join("cf.xlsx");
        std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
        let rules = vec![ConditionalRule {
            column: "amount".into(),
            operator: ">".into(),
            value: "1000".into(),
            color: "red".into(),
        }];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("<conditionalFormatting"), "{sheet}");
        assert!(sheet.contains("dxfId=\"0\""), "{sheet}");
        assert!(
            sheet.contains("amount") || sheet.contains("B2:B3"),
            "{sheet}"
        );
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"1\">"), "{styles}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn conditional_rules_support_top_and_bottom_ranks() {
        let dir = std::env::temp_dir().join(format!("csvx_xlsx_cf_rank_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("cf.csv");
        let output = dir.join("cf.xlsx");
        std::fs::write(
            &input,
            "id,amount
1,1200
2,10
3,900
",
        )
        .unwrap();
        let rules = vec![
            ConditionalRule {
                column: "amount".into(),
                operator: "top".into(),
                value: "2".into(),
                color: "green".into(),
            },
            ConditionalRule {
                column: "id".into(),
                operator: ">".into(),
                value: "0".into(),
                color: "green".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "bottom".into(),
                value: "1".into(),
                color: "red".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "top".into(),
                value: "50%".into(),
                color: "yellow".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "bottom".into(),
                value: "25%".into(),
                color: "azure".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "scale2".into(),
                value: "#F8696B,#63BE7B".into(),
                color: String::new(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "scale3".into(),
                value: "F8696B,FFEB84,63BE7B".into(),
                color: String::new(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "contains".into(),
                value: "00".into(),
                color: "blue".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "contains".into(),
                value: "a\"b".into(),
                color: "blue".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "contains".into(),
                value: "A&B<C".into(),
                color: "blue".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "contains".into(),
                value: "x>y".into(),
                color: "blue".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "dataBar".into(),
                value: "FF0000".into(),
                color: String::new(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "beginsWith".into(),
                value: "12".into(),
                color: "purple".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "beginsWith".into(),
                value: "a\"b".into(),
                color: "purple".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "beginsWith".into(),
                value: "A&B".into(),
                color: "purple".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "endsWith".into(),
                value: "00".into(),
                color: "orange".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "endsWith".into(),
                value: "B&C".into(),
                color: "orange".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "blank".into(),
                value: String::new(),
                color: "gray".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "nonblank".into(),
                value: String::new(),
                color: "cyan".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "between".into(),
                value: "500,1000".into(),
                color: "pink".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "notBetween".into(),
                value: "1,10".into(),
                color: "coral".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "notBetween".into(),
                value: "p&q,r".into(),
                color: "coral".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "between".into(),
                value: "apple,banana".into(),
                color: "pink".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "between".into(),
                value: "x&y,z".into(),
                color: "pink".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "notContains".into(),
                value: "zz".into(),
                color: "lime".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "notContains".into(),
                value: "x\"y".into(),
                color: "lime".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "notContains".into(),
                value: "P&Q".into(),
                color: "lime".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "aboveAverage".into(),
                value: String::new(),
                color: "teal".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "duplicate".into(),
                value: String::new(),
                color: "brown".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "unique".into(),
                value: String::new(),
                color: "navy".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "iconSet".into(),
                value: String::new(),
                color: String::new(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "iconSet".into(),
                value: "3Symbols".into(),
                color: String::new(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "today".into(),
                value: String::new(),
                color: "olive".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "last7Days".into(),
                value: String::new(),
                color: "maroon".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "last30Days".into(),
                value: String::new(),
                color: "silver".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "thisWeek".into(),
                value: String::new(),
                color: "gold".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "thisMonth".into(),
                value: String::new(),
                color: "magenta".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "lastMonth".into(),
                value: String::new(),
                color: "plum".into(),
            },
            ConditionalRule {
                column: "amount".into(),
                operator: "nextMonth".into(),
                value: String::new(),
                color: "violet".into(),
            },
        ];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("type=\"top10\""), "{sheet}");
        assert!(sheet.contains("rank=\"2\""), "{sheet}");
        assert!(sheet.contains("type=\"bottom10\""), "{sheet}");
        assert!(sheet.contains("rank=\"1\""), "{sheet}");
        assert!(sheet.contains("B2:B4"), "{sheet}");
        assert!(sheet.contains("rank=\"50\" percent=\"1\""), "{sheet}");
        assert!(sheet.contains("rank=\"25\" percent=\"1\""), "{sheet}");
        assert!(sheet.contains("type=\"colorScale\""), "{sheet}");
        assert!(
            sheet.contains("<cfvo type=\"percentile\" val=\"50\"/>"),
            "{sheet}"
        );
        assert!(sheet.contains("rgb=\"FFF8696B\""), "{sheet}");
        assert!(sheet.contains("rgb=\"FF63BE7B\""), "{sheet}");
        assert!(sheet.contains("type=\"containsText\""), "{sheet}");
        assert!(sheet.contains("text=\"a&quot;b\""), "{sheet}");
        assert!(sheet.contains("SEARCH(\"a\"\"b\",B2)"), "{sheet}");
        assert!(sheet.contains("text=\"A&amp;B&lt;C\""), "{sheet}");
        assert!(sheet.contains("SEARCH(\"A&amp;B&lt;C\",B2)"), "{sheet}");
        assert!(sheet.contains("SEARCH(\"x&gt;y\",B2)"), "{sheet}");
        assert!(sheet.contains("text=\"00\""), "{sheet}");
        assert!(sheet.contains("NOT(ISERROR(SEARCH(\"00\",B2)))"), "{sheet}");
        assert!(sheet.contains("type=\"dataBar\""), "{sheet}");
        assert!(sheet.contains("rgb=\"FFFF0000\""), "{sheet}");
        assert!(sheet.contains("type=\"beginsWith\""), "{sheet}");
        assert!(sheet.contains("LEFT(B2,LEN(\"12\"))=\"12\""), "{sheet}");
        assert!(sheet.contains("text=\"a&quot;b\""), "{sheet}");
        assert!(
            sheet.contains("LEFT(B2,LEN(\"a\"\"b\"))=\"a\"\"b\""),
            "{sheet}"
        );
        assert!(
            sheet.contains("LEFT(B2,LEN(\"A&amp;B\"))=\"A&amp;B\""),
            "{sheet}"
        );
        assert!(sheet.contains("type=\"endsWith\""), "{sheet}");
        assert!(sheet.contains("RIGHT(B2,LEN(\"00\"))=\"00\""), "{sheet}");
        assert!(
            sheet.contains("RIGHT(B2,LEN(\"B&amp;C\"))=\"B&amp;C\""),
            "{sheet}"
        );
        assert!(sheet.contains("type=\"containsBlanks\""), "{sheet}");
        assert!(sheet.contains("LEN(TRIM(B2))=0"), "{sheet}");
        assert!(sheet.contains("type=\"notContainsBlanks\""), "{sheet}");
        assert!(sheet.contains("LEN(TRIM(B2))>0"), "{sheet}");
        assert!(sheet.contains("operator=\"between\""), "{sheet}");
        assert!(
            sheet.contains("<formula>500</formula><formula>1000</formula>"),
            "{sheet}"
        );
        assert!(sheet.contains("operator=\"notBetween\""), "{sheet}");
        assert!(
            sheet.contains("<formula>\"apple\"</formula><formula>\"banana\"</formula>"),
            "{sheet}"
        );
        assert!(
            sheet.contains("<formula>\"x&amp;y\"</formula><formula>\"z\"</formula>"),
            "{sheet}"
        );
        assert!(
            sheet.contains("<formula>1</formula><formula>10</formula>"),
            "{sheet}"
        );
        assert!(
            sheet.contains("<formula>\"p&amp;q\"</formula><formula>\"r\"</formula>"),
            "{sheet}"
        );
        assert!(sheet.contains("type=\"notContainsText\""), "{sheet}");
        assert!(sheet.contains("ISERROR(SEARCH(\"zz\",B2))"), "{sheet}");
        assert!(sheet.contains("ISERROR(SEARCH(\"x\"\"y\",B2))"), "{sheet}");
        assert!(sheet.contains("ISERROR(SEARCH(\"P&amp;Q\",B2))"), "{sheet}");
        assert!(sheet.contains("type=\"aboveAverage\""), "{sheet}");
        assert!(sheet.contains("B2>AVERAGE(B:B)"), "{sheet}");
        assert!(sheet.contains("type=\"duplicateValues\""), "{sheet}");
        assert!(sheet.contains("type=\"uniqueValues\""), "{sheet}");
        assert!(sheet.contains("type=\"iconSet\""), "{sheet}");
        assert!(sheet.contains("iconSet=\"3TrafficLights1\""), "{sheet}");
        assert!(sheet.contains("iconSet=\"3Symbols\""), "{sheet}");
        assert!(sheet.contains("type=\"timePeriod\""), "{sheet}");
        assert!(sheet.contains("timePeriod=\"today\""), "{sheet}");
        assert!(sheet.contains("FLOOR(B2,1)=TODAY()"), "{sheet}");
        assert!(sheet.contains("timePeriod=\"last7Days\""), "{sheet}");
        assert!(
            sheet.contains("AND(FLOOR(B2,1)>TODAY()-7,FLOOR(B2,1)<=TODAY())"),
            "{sheet}"
        );
        assert!(sheet.contains("timePeriod=\"last30Days\""), "{sheet}");
        assert!(
            sheet.contains("AND(FLOOR(B2,1)>TODAY()-30,FLOOR(B2,1)<=TODAY())"),
            "{sheet}"
        );
        assert!(sheet.contains("timePeriod=\"thisWeek\""), "{sheet}");
        assert!(sheet.contains("WEEKDAY(TODAY(),2)"), "{sheet}");
        assert!(sheet.contains("timePeriod=\"thisMonth\""), "{sheet}");
        assert!(
            sheet.contains("DATE(YEAR(TODAY()),MONTH(TODAY())+0,1)"),
            "{sheet}"
        );
        assert!(sheet.contains("timePeriod=\"lastMonth\""), "{sheet}");
        assert!(
            sheet.contains("DATE(YEAR(TODAY()),MONTH(TODAY())-1,1)"),
            "{sheet}"
        );
        assert!(sheet.contains("timePeriod=\"nextMonth\""), "{sheet}");
        assert!(
            sheet.contains("DATE(YEAR(TODAY()),MONTH(TODAY())+1,1)"),
            "{sheet}"
        );
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"4\">"), "{styles}");
        assert!(sheet.contains("dxfId=\"3\""), "{sheet}");
        assert!(sheet.contains("<autoFilter ref=\"A1:B4\"/>"), "{sheet}");
        assert!(sheet.contains("sqref=\"A2:A4\""), "{sheet}");
        assert!(
            sheet.contains("<cfRule type=\"cellIs\" dxfId=\"0\" priority=\"2\" operator=\"greaterThan\"><formula>0</formula>"),
            "{sheet}"
        );

        let bad = vec![ConditionalRule {
            column: "amount".into(),
            operator: "top".into(),
            value: "0".into(),
            color: "green".into(),
        }];
        let err = csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &bad)
            .unwrap_err()
            .to_string();
        assert!(err.contains("greater than 0"), "{err}");

        for (operator, value) in [
            ("scale2", "#F8696B"),
            ("scale2", "#F8696B,#63BE7B,#FFEB84"),
            ("scale2", "#F8696B,red"),
            ("scale3", "#F8696B,#FFEB84,63BE7G"),
        ] {
            let bad = vec![ConditionalRule {
                column: "amount".into(),
                operator: operator.into(),
                value: value.into(),
                color: String::new(),
            }];
            let err = csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &bad)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("comma-separated colors") || err.contains("is not #RRGGBB"),
                "{value}: {err}"
            );
        }

        for preset in ["4Arrows", "3TrafficLights2"] {
            let bad = vec![ConditionalRule {
                column: "amount".into(),
                operator: "iconSet".into(),
                value: preset.into(),
                color: String::new(),
            }];
            let err = csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &bad)
                .unwrap_err()
                .to_string();
            assert!(err.contains("is not supported"), "{preset}: {err}");
        }

        for value in ["", "red"] {
            let bad = vec![ConditionalRule {
                column: "amount".into(),
                operator: "dataBar".into(),
                value: value.into(),
                color: String::new(),
            }];
            let err = csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &bad)
                .unwrap_err()
                .to_string();
            assert!(err.contains("is not #RRGGBB"), "{value}: {err}");
        }

        for operator in ["contains", "notContains", "beginsWith", "endsWith"] {
            let bad = vec![ConditionalRule {
                column: "amount".into(),
                operator: operator.into(),
                value: "  ".into(),
                color: "blue".into(),
            }];
            let err = csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &bad)
                .unwrap_err()
                .to_string();
            assert!(err.contains("non-empty text"), "{operator}: {err}");
        }

        for value in ["500", "500,1000,2000"] {
            let bad = vec![ConditionalRule {
                column: "amount".into(),
                operator: "between".into(),
                value: value.into(),
                color: "pink".into(),
            }];
            let err = csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &bad)
                .unwrap_err()
                .to_string();
            assert!(err.contains("two comma-separated bounds"), "{value}: {err}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn reads_back_a_streamed_export() {
        let dir = std::env::temp_dir().join(format!("csvx_xlsx_read_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("in.csv");
        let workbook = dir.join("in.xlsx");
        let back = dir.join("back.csv");
        std::fs::write(
            &input,
            "id,amount,flag,note\n1,12.5,true,a&b\n2,007,false,<x>\n",
        )
        .unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx(&input, &workbook, Delimiter::Comma, &tx).unwrap();
        read_xlsx_to_csv(&workbook, &back, None).unwrap();
        let text = std::fs::read_to_string(&back).unwrap();
        assert_eq!(
            text,
            "id,amount,flag,note\n1,12.5,true,a&b\n2,007,false,<x>\n"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn streamed_export_omits_the_dimension_hint() {
        let dir = std::env::temp_dir().join(format!("csvx_xlsx_dim_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("in.csv");
        let workbook = dir.join("in.xlsx");
        std::fs::write(&input, "id,amount\n1,2\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx(&input, &workbook, Delimiter::Comma, &tx).unwrap();
        let file = std::fs::File::open(&workbook).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut sheet = String::new();
        use std::io::Read as _;
        zip.by_name("xl/worksheets/sheet1.xml")
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(!sheet.contains("<dimension"), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn reads_a_named_sheet() {
        let dir = std::env::temp_dir().join(format!("csvx_xlsx_sheet_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let workbook = dir.join("book.xlsx");
        let back = dir.join("data.csv");
        write_sheets(
            &workbook,
            &[
                Sheet {
                    name: "Summary".into(),
                    headers: vec!["city".into(), "n".into()],
                    rows: vec![vec!["A".into(), "2".into()]],
                },
                Sheet {
                    name: "Data".into(),
                    headers: vec!["id".into(), "name".into()],
                    rows: vec![vec!["7".into(), "x&y".into()]],
                },
            ],
        )
        .unwrap();
        read_xlsx_to_csv(&workbook, &back, Some("data")).unwrap();
        assert_eq!(std::fs::read_to_string(&back).unwrap(), "id,name\n7,x&y\n");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn writes_multiple_sheets() {
        let output = temp_path("multi.xlsx");
        write_sheets(
            &output,
            &[
                Sheet {
                    name: "Summary".into(),
                    headers: vec!["city".into(), "n".into()],
                    rows: vec![vec!["A".into(), "2".into()]],
                },
                Sheet {
                    name: "Data".into(),
                    headers: vec!["id".into()],
                    rows: vec![vec!["1".into()]],
                },
            ],
        )
        .unwrap();
        let workbook = read_zip(&output, "xl/workbook.xml");
        assert!(workbook.contains("Summary"), "{workbook}");
        assert!(workbook.contains("Data"), "{workbook}");
        std::fs::remove_file(output).ok();
    }

    #[test]
    fn reads_shared_strings_and_cached_formula_values() {
        let shared = vec!["name".to_string(), "Ada".to_string()];
        let xml = r#"<sheetData>
            <row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1"><v>2</v></c></row>
        </sheetData>"#;
        let rows = sheet_rows(xml, &shared, &[]).unwrap();
        assert_eq!(rows[0].1, vec!["name", "Ada", "2"]);
    }

    #[test]
    fn formula_without_a_cached_value_is_an_error() {
        let xml = r#"<sheetData>
            <row r="1"><c r="A1"><f>SUM(B1:B2)</f></c></row>
        </sheetData>"#;
        let error = sheet_rows(xml, &[], &[]).unwrap_err().to_string();
        assert!(
            error.contains("formula cell A1 has no cached value"),
            "{error}"
        );
    }

    #[test]
    fn a_missing_shared_string_index_is_an_error_not_an_empty_cell() {
        let xml = r#"<sheetData>
            <row r="1"><c r="A1" t="s"><v>99</v></c></row>
        </sheetData>"#;
        let error = sheet_rows(xml, &[], &[]).unwrap_err().to_string();
        assert!(error.contains("points at missing index 99"), "{error}");
    }

    #[test]
    fn merged_cells_keep_the_stored_top_left_value_without_inventing_others() {
        let xml = r#"<sheetData>
            <row r="1"><c r="A1" t="inlineStr"><is><t>merged</t></is></c></row>
            <row r="2"><c r="A2"><v>1</v></c></row>
        </sheetData>
        <mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#;
        let rows = sheet_rows(xml, &[], &[]).unwrap();
        assert_eq!(rows[0].1, vec!["merged"], "only A1 has a stored value");
    }

    #[test]
    fn date_serials_carry_time_fractions_and_time_only_cells() {
        assert_eq!(serial_to_date(45292.0), Some("2024-01-01".into()));
        assert_eq!(serial_to_date(45292.5), Some("2024-01-01T12:00:00".into()));
        assert_eq!(serial_to_date(0.25), Some("06:00:00".into()));
        assert_eq!(serial_to_date(60.0), Some("1900-02-29".into()));
        assert_eq!(serial_to_date(-1.0), None);
        assert_eq!(
            serial_to_date_with_system(0.0, true),
            Some("1904-01-01".into())
        );
        assert_eq!(
            serial_to_date_with_system(1.0, true),
            Some("1904-01-02".into())
        );
        assert_eq!(
            serial_to_date_with_system(0.5, true),
            Some("1904-01-01T12:00:00".into())
        );
        let rows = sheet_rows(
            r#"<sheetData><row r="1"><c r="A1" s="1"><v>45292.5</v></c></row></sheetData>"#,
            &[],
            &[false, true],
        )
        .unwrap();
        assert_eq!(rows[0].1, vec!["2024-01-01T12:00:00"]);
    }

    #[test]
    fn sheet_rows_stops_before_an_unbounded_worksheet() {
        let xml = r#"<sheetData>
            <row r="1"><c r="A1"><v>1</v></c></row>
            <row r="2"><c r="A2"><v>2</v></c></row>
            <row r="3"><c r="A3"><v>3</v></c></row>
        </sheetData>"#;
        let error = sheet_rows_with_limit(xml, &[], &[], 2)
            .unwrap_err()
            .to_string();
        assert!(error.contains("at most 2 sheet rows"), "{error}");
    }

    #[test]
    fn table_from_rows_skips_empty_rows_and_enforces_the_limit() {
        let rows = vec![
            (1, vec!["id".to_string()]),
            (2, vec![String::new()]),
            (3, vec!["1".to_string()]),
            (4, vec!["2".to_string()]),
            (5, vec!["3".to_string()]),
        ];
        let error = table_from_rows(rows, 2).unwrap_err().to_string();
        assert!(error.contains("at most 2 data rows"), "{error}");
    }

    #[test]
    fn attributes_do_not_collide_on_prefixes_or_escapes() {
        let attrs = r#"r="A1" r:id="rId1" t="s" s="1" name="Sheet &amp; Data""#;
        assert_eq!(attr(attrs, "r").as_deref(), Some("A1"));
        assert_eq!(attr(attrs, "r:id").as_deref(), Some("rId1"));
        assert_eq!(attr(attrs, "t").as_deref(), Some("s"));
        assert_eq!(attr(attrs, "s").as_deref(), Some("1"));
        assert_eq!(attr(attrs, "name").as_deref(), Some("Sheet & Data"));
    }

    #[test]
    fn workbook_sheet_states_are_parsed() {
        let xml = r#"<workbook><sheets>
            <sheet name="Hidden" sheetId="1" state="hidden" r:id="rId1"/>
            <sheet name="Very" sheetId="2" state="veryHidden" r:id="rId2"/>
            <sheet name="Visible" sheetId="3" r:id="rId3"/>
        </sheets></workbook>"#;
        let sheets = workbook_sheets(xml);
        assert_eq!(sheets.len(), 3);
        assert!(sheets[0].hidden);
        assert!(sheets[1].hidden);
        assert!(!sheets[2].hidden);
    }

    #[test]
    fn hidden_sheets_are_not_selected_by_default() {
        let sheets = vec![
            SheetRef {
                name: "Hidden".into(),
                rid: "rId1".into(),
                hidden: true,
            },
            SheetRef {
                name: "Visible".into(),
                rid: "rId2".into(),
                hidden: false,
            },
        ];
        assert_eq!(select_sheet(&sheets, None).unwrap().name, "Visible");
        assert_eq!(
            select_sheet(&sheets, Some("hidden")).unwrap().name,
            "Hidden"
        );
    }

    #[test]
    fn rows_are_ordered_by_their_xml_reference() {
        let xml = r#"<sheetData>
            <row r="2"><c r="A2"><v>2</v></c></row>
            <row r="1"><c r="A1"><v>1</v></c></row>
        </sheetData>"#;
        let rows = sheet_rows(xml, &[], &[]).unwrap();
        assert_eq!(rows[0].0, 1);
        assert_eq!(rows[1].0, 2);
    }

    #[test]
    fn row_breaks_are_not_mistaken_for_rows() {
        let xml = r#"<sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><rowBreaks count="1"><break id="1"/></rowBreaks>"#;
        let rows = sheet_rows(xml, &[], &[]).unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn a_row_beyond_excels_limit_is_an_error() {
        let xml = r#"<sheetData><row r="1048577"><c r="A1048577"><v>1</v></c></row></sheetData>"#;
        let error = sheet_rows(xml, &[], &[]).unwrap_err().to_string();
        assert!(error.contains("row limit"), "{error}");
    }

    #[test]
    fn a_cell_reference_must_match_its_row() {
        let xml = r#"<sheetData><row r="1"><c r="A2"><v>1</v></c></row></sheetData>"#;
        let error = sheet_rows(xml, &[], &[]).unwrap_err().to_string();
        assert!(error.contains("does not belong to row 1"), "{error}");
    }

    #[test]
    fn an_invalid_row_reference_is_an_error() {
        let xml = r#"<sheetData><row r="x"><c r="A1"><v>1</v></c></row></sheetData>"#;
        let error = sheet_rows(xml, &[], &[]).unwrap_err().to_string();
        assert!(error.contains("row reference"), "{error}");
    }

    #[test]
    fn an_invalid_cell_reference_is_an_error() {
        let xml = r#"<sheetData><row r="1"><c r="1A"><v>1</v></c></row></sheetData>"#;
        let error = sheet_rows(xml, &[], &[]).unwrap_err().to_string();
        assert!(error.contains("is invalid"), "{error}");
    }

    #[test]
    fn a_cell_beyond_excels_column_limit_is_an_error() {
        let xml = r#"<sheetData><row r="1"><c r="XFE1"><v>1</v></c></row></sheetData>"#;
        let error = sheet_rows(xml, &[], &[]).unwrap_err().to_string();
        assert!(error.contains("16384 column limit"), "{error}");
    }

    #[test]
    fn custom_time_formats_are_recognized_and_render_as_clock() {
        let styles = r#"<numFmts count="1"><numFmt numFmtId="166" formatCode="hh:mm:ss"/></numFmts><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="166"/></cellXfs>"#;
        assert_eq!(date_style_map(styles), vec![false, true]);
        let rows = sheet_rows(
            r#"<sheetData><row r="1"><c r="A1" s="1"><v>0.5</v></c></row></sheetData>"#,
            &[],
            &date_style_map(styles),
        )
        .unwrap();
        assert_eq!(rows[0].1, vec!["12:00:00"]);
    }

    #[test]
    fn cached_string_and_boolean_formula_values_are_read() {
        let xml = r#"<sheetData>
            <row r="1"><c r="A1" t="str"><f>CONCAT("a","b")</f><v>ab</v></c><c r="B1" t="b"><f>1=1</f><v>1</v></c></row>
        </sheetData>"#;
        let rows = sheet_rows(xml, &[], &[]).unwrap();
        assert_eq!(rows[0].1, vec!["ab", "true"]);
    }

    #[test]
    fn column_formats_fall_back_when_the_first_data_row_has_no_styles() {
        use crate::layout::NumberFormat;
        let header = vec!["a".to_string(), "b".to_string()];
        let style_formats = vec![None, Some(NumberFormat::parse("#,##0.00").unwrap())];
        let plain = column_formats_for(&header, &[0], &style_formats);
        assert!(!has_any_format(&plain), "{plain:?}");
        let styled = column_formats_for(&header, &[0, 1], &style_formats);
        assert!(has_any_format(&styled), "{styled:?}");
        assert_eq!(styled[1].1, Some(NumberFormat::parse("#,##0.00").unwrap()));
    }

    #[test]
    fn builtin_time_number_formats_are_not_collapsed_to_dates() {
        let styles = r#"<cellXfs count="5">
            <xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="20"/>
            <xf numFmtId="21"/><xf numFmtId="22"/>
        </cellXfs>"#;
        let formats = style_number_formats(styles);
        assert!(formats[0].is_none());
        assert!(matches!(
            formats[1],
            Some(crate::layout::NumberFormat::DateTime { ref pattern }) if pattern == "yyyy-mm-dd"
        ));
        assert!(matches!(
            formats[2],
            Some(crate::layout::NumberFormat::DateTime { ref pattern }) if pattern == "hh:mm"
        ));
        assert!(matches!(
            formats[3],
            Some(crate::layout::NumberFormat::DateTime { ref pattern }) if pattern == "hh:mm:ss"
        ));
        assert!(matches!(
            formats[4],
            Some(crate::layout::NumberFormat::DateTime { ref pattern }) if pattern == "yyyy-mm-dd hh:mm"
        ));
    }

    #[test]
    fn custom_date_number_formats_are_recognized() {
        let styles = r#"<numFmts count="2">
            <numFmt numFmtId="164" formatCode="yyyy/mm/dd"/>
            <numFmt numFmtId="165" formatCode="0.00%"/>
        </numFmts>
        <cellXfs count="3"><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="165"/></cellXfs>"#;
        assert_eq!(date_style_map(styles), vec![false, true, false]);
        let rows = sheet_rows(
            r#"<sheetData><row r="1"><c r="A1" s="1"><v>45292</v></c><c r="B1" s="2"><v>0.5</v></c></row></sheetData>"#,
            &[],
            &date_style_map(styles),
        )
        .unwrap();
        assert_eq!(rows[0].1, vec!["2024-01-01", "0.5"]);
    }

    #[test]
    fn datetime_cells_are_written_with_a_time_fraction() {
        use crate::layout::NumberFormat;
        let format = NumberFormat::parse("yyyy-mm-dd hh:mm").unwrap();
        let mut out = String::new();
        write_formatted_cell(&mut out, 0, 2, "2024-01-02T03:30:00", &format, Some(4));
        assert!(out.contains("s=\"4\""), "{out}");
        assert!(out.contains("45293.145"), "{out}");
    }

    #[test]
    fn slash_date_formats_map_into_export_styles() {
        use crate::layout::NumberFormat;
        let path = temp_path("slash.xlsx");
        let sheet = Sheet {
            name: "slash".to_string(),
            headers: vec!["us".into(), "eu".into(), "stamp".into(), "ampm".into()],
            rows: vec![vec![
                "2024-01-02".into(),
                "2024-01-02".into(),
                "2024-01-02T09:05:07".into(),
                "2024-01-02T13:05:00".into(),
            ]],
        };
        write_sheets_with_formats(
            &path,
            &[sheet],
            &[vec![
                NumberFormat::parse("m/d/yyyy").unwrap(),
                NumberFormat::parse("mm/dd/yyyy").unwrap(),
                NumberFormat::parse("m/d/yyyy h:mm:ss").unwrap(),
                NumberFormat::parse("mm/dd/yyyy h:mm am/pm").unwrap(),
            ]],
        )
        .unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"m/d/yyyy\""), "{styles}");
        assert!(styles.contains("formatCode=\"mm/dd/yyyy\""), "{styles}");
        assert!(
            styles.contains("formatCode=\"m/d/yyyy h:mm:ss\""),
            "{styles}"
        );
        assert!(
            styles.contains("formatCode=\"mm/dd/yyyy h:mm am/pm\""),
            "{styles}"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn dotted_and_dashed_formats_map_into_export_styles() {
        use crate::layout::NumberFormat;
        let path = temp_path("dotted.xlsx");
        let sheet = Sheet {
            name: "dotted".to_string(),
            headers: vec!["when".into(), "stamp".into()],
            rows: vec![vec!["2024-01-02".into(), "2024-01-02T13:04:05".into()]],
        };
        write_sheets_with_formats(
            &path,
            &[sheet],
            &[vec![
                NumberFormat::parse("dd.mm.yyyy").unwrap(),
                NumberFormat::parse("dd-mm-yyyy h:mm:ss am/pm").unwrap(),
            ]],
        )
        .unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"dd.mm.yyyy\""), "{styles}");
        assert!(
            styles.contains("formatCode=\"dd-mm-yyyy h:mm:ss am/pm\""),
            "{styles}"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn coloured_formats_map_into_export_styles() {
        use crate::layout::NumberFormat;
        let path = temp_path("colored.xlsx");
        let sheet = Sheet {
            name: "colored".to_string(),
            headers: vec!["amount".into(), "rate".into()],
            rows: vec![vec!["1234.5".into(), "0.125".into()]],
        };
        write_sheets_with_formats(
            &path,
            &[sheet],
            &[vec![
                NumberFormat::parse("[Red]#,##0.00").unwrap(),
                NumberFormat::parse("[Blue]0.0%").unwrap(),
            ]],
        )
        .unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"[Red]#,##0.00\""), "{styles}");
        assert!(styles.contains("formatCode=\"[Blue]0.0%\""), "{styles}");
        let sheet = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("<v>1234.5</v>"), "{sheet}");
        assert!(sheet.contains("<v>0.125</v>"), "{sheet}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn header_freeze_can_be_disabled() {
        use crate::layout::NumberFormat;
        let dir = temp_path("nofreeze");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("nofreeze.csv");
        let output = dir.join("nofreeze.xlsx");
        std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let formats = vec![("amount".to_string(), NumberFormat::parse("0.00").unwrap())];
        csv_to_xlsx_without_freeze(&input, &output, Delimiter::Comma, &tx, &[], &formats).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(!sheet.contains("<pane "), "{sheet}");
        assert!(sheet.contains("<autoFilter"), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_export_can_skip_header_freeze() {
        let dir = temp_path("multinofreeze");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_without_freeze(&path, &sheets).unwrap();
        for part in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
            let xml = read_zip(&path, part);
            assert!(!xml.contains("<pane "), "{part}: {xml}");
            assert!(xml.contains("<autoFilter"), "{part}: {xml}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn auto_filter_can_be_disabled() {
        let dir = temp_path("nofilter");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("nofilter.csv");
        let output = dir.join("nofilter.xlsx");
        std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_without_auto_filter(&input, &output, Delimiter::Comma, &tx, &[], &[]).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(!sheet.contains("<autoFilter"), "{sheet}");
        assert!(sheet.contains("<pane "), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn date_and_time_validations_convert_iso_bounds_to_serials() {
        let dir = temp_path("validation date time");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dates.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["day".into(), "hour".into()],
            rows: vec![vec!["2024-01-01".into(), "09:00".into()]],
        }];
        let validations = vec![
            DataValidation {
                column: "day".to_string(),
                values: Vec::new(),
                formula: None,
                prompt_title: None,
                prompt_message: None,
                error_title: None,
                error_message: None,
                allow_blank: true,
                numeric: Some(NumericValidation {
                    kind: NumericKind::Date,
                    min: Some("2024-01-01".to_string()),
                    max: Some("2024-12-31".to_string()),
                }),
                error_style: None,
                list_range: None,
            },
            DataValidation {
                column: "hour".to_string(),
                values: Vec::new(),
                formula: None,
                prompt_title: None,
                prompt_message: None,
                error_title: None,
                error_message: None,
                allow_blank: false,
                numeric: Some(NumericValidation {
                    kind: NumericKind::Time,
                    min: Some("09:00".to_string()),
                    max: Some("17:00".to_string()),
                }),
                error_style: None,
                list_range: None,
            },
        ];
        write_sheets_with_formats_widths_and_protection(
            &path,
            &sheets,
            &[Vec::new()],
            &[Vec::new()],
            true,
            false,
            false,
            None,
            true,
            true,
            &[],
            &validations,
        )
        .unwrap();
        let sheet = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(
            sheet.contains("type=\"date\" operator=\"between\""),
            "{sheet}"
        );
        assert!(sheet.contains("<formula1>45292</formula1>"), "{sheet}");
        assert!(sheet.contains("<formula2>45657</formula2>"), "{sheet}");
        assert!(
            sheet.contains("type=\"time\" operator=\"between\""),
            "{sheet}"
        );
        assert!(sheet.contains("<formula1>0.375</formula1>"), "{sheet}");
        let error = xlsx_data_validations(&path, None).unwrap();
        assert_eq!(error.len(), 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validation_list_ranges_use_a_formula_reference() {
        let dir = temp_path("validation list range");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("range.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["status".into()],
            rows: vec![vec!["good".into()]],
        }];
        let validations = vec![DataValidation {
            column: "status".to_string(),
            values: Vec::new(),
            formula: None,
            prompt_title: Some("Status".to_string()),
            prompt_message: None,
            error_title: None,
            error_message: None,
            allow_blank: false,
            numeric: None,
            error_style: None,
            list_range: Some("$A$2:$A$10".to_string()),
        }];
        write_sheets_with_formats_widths_and_protection(
            &path,
            &sheets,
            &[Vec::new()],
            &[Vec::new()],
            true,
            false,
            false,
            None,
            true,
            true,
            &[],
            &validations,
        )
        .unwrap();
        let sheet = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("type=\"list\""), "{sheet}");
        assert!(sheet.contains("<formula1>$A$2:$A$10</formula1>"), "{sheet}");
        assert!(!sheet.contains("$A$2:$A$10,"), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validations_read_back_lists_and_ranges() {
        let dir = temp_path("validation readback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("readback.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["status".into(), "amount".into()],
            rows: vec![vec!["good".into(), "10".into()]],
        }];
        let validations = vec![
            DataValidation {
                column: "status".to_string(),
                values: vec!["good".to_string(), "bad".to_string()],
                formula: None,
                prompt_title: Some("Status".to_string()),
                prompt_message: Some("Choose good or bad".to_string()),
                error_title: Some("Bad".to_string()),
                error_message: Some("Pick good or bad".to_string()),
                allow_blank: true,
                numeric: None,
                error_style: Some("warning".to_string()),
                list_range: None,
            },
            DataValidation {
                column: "amount".to_string(),
                values: Vec::new(),
                formula: None,
                prompt_title: None,
                prompt_message: None,
                error_title: None,
                error_message: None,
                allow_blank: false,
                numeric: Some(NumericValidation {
                    kind: NumericKind::Whole,
                    min: Some("0".to_string()),
                    max: Some("1200".to_string()),
                }),
                error_style: None,
                list_range: None,
            },
        ];
        write_sheets_with_formats_widths_and_protection(
            &path,
            &sheets,
            &[Vec::new()],
            &[Vec::new()],
            true,
            false,
            false,
            None,
            true,
            true,
            &[],
            &validations,
        )
        .unwrap();
        let sheet_xml = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(sheet_xml.contains("errorStyle=\"warning\""), "{sheet_xml}");
        let read = xlsx_data_validations(&path, None).unwrap();
        assert_eq!(read.len(), 2, "{read:?}");
        let list = read
            .iter()
            .find(|validation| validation.column == "A")
            .unwrap();
        assert_eq!(list.kind, "list");
        assert_eq!(list.range, "A2:A2");
        assert_eq!(list.formula1.as_deref(), Some("\"good,bad\""));
        assert_eq!(list.prompt_title.as_deref(), Some("Status"));
        assert_eq!(list.prompt_message.as_deref(), Some("Choose good or bad"));
        assert_eq!(list.error_title.as_deref(), Some("Bad"));
        assert_eq!(list.error_style.as_deref(), Some("warning"));
        assert!(list.allow_blank);
        let range = read
            .iter()
            .find(|validation| validation.column == "B")
            .unwrap();
        assert_eq!(range.kind, "whole");
        assert_eq!(range.operator, "between");
        assert_eq!(range.formula1.as_deref(), Some("0"));
        assert_eq!(range.formula2.as_deref(), Some("1200"));
        assert!(!range.allow_blank);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn numeric_data_validations_write_whole_and_decimal_bounds() {
        let dir = temp_path("numeric validations");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("numeric.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into(), "amount".into()],
            rows: vec![vec!["1".into(), "10".into()]],
        }];
        let validations = vec![
            DataValidation {
                column: "amount".to_string(),
                values: Vec::new(),
                formula: None,
                prompt_title: Some("Amount".to_string()),
                prompt_message: Some("Enter 0-1200".to_string()),
                error_title: None,
                error_message: None,
                allow_blank: true,
                numeric: Some(NumericValidation {
                    kind: NumericKind::Whole,
                    min: Some("0".to_string()),
                    max: Some("1200".to_string()),
                }),
                error_style: None,
                list_range: None,
            },
            DataValidation {
                column: "id".to_string(),
                values: Vec::new(),
                formula: None,
                prompt_title: None,
                prompt_message: None,
                error_title: None,
                error_message: None,
                allow_blank: false,
                numeric: Some(NumericValidation {
                    kind: NumericKind::Decimal,
                    min: Some("0.5".to_string()),
                    max: None,
                }),
                error_style: None,
                list_range: None,
            },
        ];
        write_sheets_with_formats_widths_and_protection(
            &path,
            &sheets,
            &[Vec::new()],
            &[Vec::new()],
            true,
            false,
            false,
            None,
            true,
            true,
            &[],
            &validations,
        )
        .unwrap();
        let sheet = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(
            sheet.contains("type=\"whole\" operator=\"between\""),
            "{sheet}"
        );
        assert!(sheet.contains("<formula2>1200</formula2>"), "{sheet}");
        assert!(sheet.contains("promptTitle=\"Amount\""), "{sheet}");
        assert!(
            sheet.contains("type=\"decimal\" operator=\"greaterThanOrEqual\""),
            "{sheet}"
        );
        assert!(sheet.contains("<formula1>0.5</formula1>"), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn options_can_disable_freeze_and_filter_with_formats() {
        use crate::layout::NumberFormat;
        let dir = temp_path("options");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("options.csv");
        let output = dir.join("options.xlsx");
        std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let formats = vec![("amount".to_string(), NumberFormat::parse("0.00").unwrap())];
        csv_to_xlsx_with_options(
            &input,
            &output,
            Delimiter::Comma,
            &tx,
            &[],
            &formats,
            false,
            false,
        )
        .unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(!sheet.contains("<pane "), "{sheet}");
        assert!(!sheet.contains("<autoFilter"), "{sheet}");
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"0.00\""), "{styles}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_options_keep_formats_without_freeze_or_filter() {
        use crate::layout::NumberFormat;
        let dir = temp_path("multiformatoptions");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into(), "amount".into()],
                rows: vec![vec!["1".into(), "10".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["rate".into()],
                rows: vec![vec!["0.25".into()]],
            },
        ];
        let formats = vec![
            vec![
                NumberFormat::parse("0").unwrap(),
                NumberFormat::parse("0.00").unwrap(),
            ],
            vec![NumberFormat::parse("0.0%").unwrap()],
        ];
        write_sheets_with_options_and_formats(&path, &sheets, &formats, false, false).unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"0.00\""), "{styles}");
        assert!(styles.contains("formatCode=\"0.0%\""), "{styles}");
        for part in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
            let xml = read_zip(&path, part);
            assert!(!xml.contains("<pane "), "{part}: {xml}");
            assert!(!xml.contains("<autoFilter"), "{part}: {xml}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validation_lists_are_written_as_dropdowns() {
        let dir = temp_path("validation");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("validation.csv");
        let output = dir.join("validation.xlsx");
        std::fs::write(&input, "id,status\n1,good\n2,ok\n3,bad\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let validations = vec![
            DataValidation {
                column: "status".to_string(),
                values: vec!["good".into(), "ok".into(), "bad".into()],
                formula: None,
                prompt_title: None,
                prompt_message: None,
                error_title: None,
                error_message: None,
                allow_blank: false,
                numeric: None,
                error_style: None,
                list_range: None,
            },
            DataValidation {
                column: "id".to_string(),
                values: vec!["1".into(), "2".into(), "3".into()],
                formula: None,
                prompt_title: None,
                prompt_message: None,
                error_title: None,
                error_message: None,
                allow_blank: false,
                numeric: None,
                error_style: None,
                list_range: None,
            },
        ];
        csv_to_xlsx_with_validations(&input, &output, Delimiter::Comma, &tx, &validations).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("<dataValidations count=\"2\">"), "{sheet}");
        assert!(sheet.contains("type=\"list\""), "{sheet}");
        assert!(sheet.contains("sqref=\"B2:B4\""), "{sheet}");
        assert!(sheet.contains("sqref=\"A2:A4\""), "{sheet}");
        assert!(sheet.contains("<formula1>\"1,2,3\"</formula1>"), "{sheet}");
        assert!(
            sheet.contains("<formula1>\"good,ok,bad\"</formula1>"),
            "{sheet}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validation_custom_formulas_are_written() {
        let dir = temp_path("validationformula");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("validation.csv");
        let output = dir.join("validation.xlsx");
        std::fs::write(&input, "id,amount\n1,10\n2,-5\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let validations = vec![DataValidation {
            column: "amount".to_string(),
            values: Vec::new(),
            formula: Some("AND(B2>0,B2<100)".to_string()),
            prompt_title: None,
            prompt_message: None,
            error_title: None,
            error_message: None,
            allow_blank: false,
            numeric: None,
            error_style: None,
            list_range: None,
        }];
        csv_to_xlsx_with_validations(&input, &output, Delimiter::Comma, &tx, &validations).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("type=\"custom\""), "{sheet}");
        assert!(
            sheet.contains("<formula1>AND(B2&gt;0,B2&lt;100)</formula1>"),
            "{sheet}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validation_prompts_are_escaped_attributes() {
        let dir = temp_path("validationprompt");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("validation.csv");
        let output = dir.join("validation.xlsx");
        std::fs::write(&input, "id,status\n1,good\n2,ok\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let validations = vec![DataValidation {
            column: "status".to_string(),
            values: vec!["good".into(), "ok".into()],
            formula: None,
            prompt_title: Some("Status \"pick\"".to_string()),
            prompt_message: Some("Choose <one> & confirm".to_string()),
            error_title: None,
            error_message: None,
            allow_blank: false,
            numeric: None,
            error_style: None,
            list_range: None,
        }];
        csv_to_xlsx_with_validations(&input, &output, Delimiter::Comma, &tx, &validations).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("showInputMessage=\"1\""), "{sheet}");
        assert!(
            sheet.contains("promptTitle=\"Status &quot;pick&quot;\""),
            "{sheet}"
        );
        assert!(
            sheet.contains("prompt=\"Choose &lt;one&gt; &amp; confirm\""),
            "{sheet}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validation_error_prompts_are_written() {
        let dir = temp_path("validationerror");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("validation.csv");
        let output = dir.join("validation.xlsx");
        std::fs::write(&input, "id,status\n1,good\n2,ok\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let validations = vec![DataValidation {
            column: "status".to_string(),
            values: vec!["good".into(), "ok".into()],
            formula: None,
            prompt_title: None,
            prompt_message: None,
            error_title: Some("Bad status".to_string()),
            error_message: Some("Pick \"good\" or ok".to_string()),
            allow_blank: false,
            numeric: None,
            error_style: None,
            list_range: None,
        }];
        csv_to_xlsx_with_validations(&input, &output, Delimiter::Comma, &tx, &validations).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("showErrorMessage=\"1\""), "{sheet}");
        assert!(sheet.contains("errorTitle=\"Bad status\""), "{sheet}");
        assert!(
            sheet.contains("error=\"Pick &quot;good&quot; or ok\""),
            "{sheet}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validation_can_allow_blank_cells() {
        let dir = temp_path("validationblank");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("validation.csv");
        let output = dir.join("validation.xlsx");
        std::fs::write(&input, "id,status\n1,good\n2,ok\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let validations = vec![DataValidation {
            column: "status".to_string(),
            values: vec!["good".into(), "ok".into()],
            formula: None,
            prompt_title: None,
            prompt_message: None,
            error_title: None,
            error_message: None,
            allow_blank: true,
            numeric: None,
            error_style: None,
            list_range: None,
        }];
        csv_to_xlsx_with_validations(&input, &output, Delimiter::Comma, &tx, &validations).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(sheet.contains("allowBlank=\"1\""), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn worksheet_protection_is_written_before_filtering() {
        let dir = temp_path("protect");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("protect.csv");
        let output = dir.join("protect.xlsx");
        std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_protection(&input, &output, Delimiter::Comma, &tx).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(
            sheet.contains("<sheetProtection sheet=\"1\" objects=\"1\" scenarios=\"1\"/>"),
            "{sheet}"
        );
        assert!(sheet.contains("<autoFilter"), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn explicit_column_widths_are_written() {
        let dir = temp_path("widths");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("widths.csv");
        let output = dir.join("widths.xlsx");
        std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let widths = vec![("amount".to_string(), 20.0)];
        csv_to_xlsx_with_column_widths(&input, &output, Delimiter::Comma, &tx, &widths).unwrap();
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert!(
            sheet.contains("<col min=\"2\" max=\"2\" width=\"20\" customWidth=\"1\"/>"),
            "{sheet}"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn single_sheet_protection_rejects_unknown_sheets() {
        let dir = temp_path("protection single unknown");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.xlsx");
        let sheets = vec![Sheet {
            name: "known".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_protection_password(&path, &sheets, "test").unwrap();
        let error = xlsx_sheet_protection(&path, Some("missing")).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains("missing"), "{error}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn merged_ranges_are_written_and_read_back() {
        let dir = temp_path("merged writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("merged-out.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["title".into(), "value".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_merges(&path, &sheets, &[vec!["A1:B1".to_string()]]).unwrap();
        let sheet = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(
            sheet.contains("<mergeCells count=\"1\"><mergeCell ref=\"A1:B1\"/></mergeCells>"),
            "{sheet}"
        );
        let ranges = xlsx_merged_ranges(&path, None).unwrap();
        assert_eq!(ranges, vec!["A1:B1".to_string()]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn column_widths_are_written_and_read_back() {
        let dir = temp_path("widths readback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("widths.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into(), "amount".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        let widths = vec![vec![("id".to_string(), 9.0), ("amount".to_string(), 12.0)]];
        write_sheets_with_formats_and_widths(&path, &sheets, &[Vec::new()], &widths).unwrap();
        let found = xlsx_column_widths(&path, None).unwrap();
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].column, "A");
        assert!((found[0].width - 9.0).abs() < 1e-9, "{found:?}");
        assert_eq!(found[1].column, "B");
        assert!((found[1].width - 12.0).abs() < 1e-9, "{found:?}");
        assert!(found[0].custom_width);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn row_heights_are_written_and_read_back() {
        let dir = temp_path("row height writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("heights-out.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_heights(&path, &sheets, &[vec![(1, 30.0), (2, 18.5)]]).unwrap();
        let heights = xlsx_row_heights(&path, None).unwrap();
        assert_eq!(heights.len(), 2, "{heights:?}");
        assert_eq!(heights[0].height, 30.0);
        assert_eq!(heights[1].height, 18.5);
        assert!(heights[0].custom_height);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn row_heights_are_read_back() {
        let dir = temp_path("row height readback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rows.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1" ht="30" customHeight="1"><c r="A1"><v>1</v></c></row><row r="2" ht="15"><c r="A2"><v>2</v></c></row></sheetData></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let heights = xlsx_row_heights(&path, None).unwrap();
        assert_eq!(
            heights,
            vec![
                RowHeight {
                    row: 1,
                    height: 30.0,
                    custom_height: true
                },
                RowHeight {
                    row: 2,
                    height: 15.0,
                    custom_height: false
                }
            ]
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn hidden_rows_and_columns_are_read_back() {
        let dir = temp_path("hidden readback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hidden.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cols><col min="2" max="3" hidden="1" width="9"/></cols><sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2" hidden="1"><c r="A2"><v>2</v></c></row></sheetData></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let layout = xlsx_hidden_layout(&path, None).unwrap();
        assert_eq!(layout.rows, vec![2]);
        assert_eq!(layout.columns, vec!["B".to_string(), "C".to_string()]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn core_properties_are_written_and_read_back() {
        let dir = temp_path("core properties writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("props-out.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        let properties = CoreProperties {
            title: Some("Quarterly".to_string()),
            creator: Some("csvx".to_string()),
            created: Some("2026-01-01T00:00:00Z".to_string()),
            modified: None,
        };
        write_sheets_with_properties(&path, &sheets, &properties).unwrap();
        let read_back = xlsx_core_properties(&path).unwrap();
        assert_eq!(read_back.title.as_deref(), Some("Quarterly"));
        assert_eq!(read_back.creator.as_deref(), Some("csvx"));
        assert_eq!(read_back.created.as_deref(), Some("2026-01-01T00:00:00Z"));
        assert_eq!(read_back.modified, None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn core_properties_can_be_set_after_export() {
        let dir = temp_path("props postprocess");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("props-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let properties = CoreProperties {
            title: Some("Set later".to_string()),
            creator: Some("csvx".to_string()),
            created: None,
            modified: None,
        };
        xlsx_set_core_properties(&path, &properties).unwrap();
        let read_back = xlsx_core_properties(&path).unwrap();
        assert_eq!(read_back.title.as_deref(), Some("Set later"));
        assert_eq!(read_back.creator.as_deref(), Some("csvx"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn core_properties_are_read_back() {
        let dir = temp_path("core properties");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("props.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        let core = r#"<?xml version="1.0"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>Report</dc:title><dc:creator>Lead</dc:creator><dcterms:created xsi:type="dcterms:W3CDTF">2026-01-02T03:04:05Z</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">2026-02-03T04:05:06Z</dcterms:modified></cp:coreProperties>"#;
        zip.start_file(
            "docProps/core.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(core.as_bytes()).unwrap();
        zip.finish().unwrap();
        let properties = xlsx_core_properties(&path).unwrap();
        assert_eq!(properties.title.as_deref(), Some("Report"));
        assert_eq!(properties.creator.as_deref(), Some("Lead"));
        assert_eq!(properties.created.as_deref(), Some("2026-01-02T03:04:05Z"));
        assert_eq!(properties.modified.as_deref(), Some("2026-02-03T04:05:06Z"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_visibility_states_are_written_and_read_back() {
        let dir = temp_path("sheet visibility writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("visibility-out.xlsx");
        let sheets = vec![
            Sheet {
                name: "shown".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "secret".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_visibility(
            &path,
            &sheets,
            &["visible".to_string(), "hidden".to_string()],
        )
        .unwrap();
        let states = xlsx_sheet_visibility(&path).unwrap();
        assert_eq!(states.len(), 2);
        assert_eq!(states[0].state, "visible");
        assert_eq!(states[1].state, "hidden");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheets_can_be_hidden_after_export() {
        let dir = temp_path("hide postprocess");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hidden-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_hide_sheets(&path, &["one".to_string()]).unwrap();
        let states = xlsx_sheet_visibility(&path).unwrap();
        assert_eq!(states[0].state, "hidden");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_visibility_states_are_read_back() {
        let dir = temp_path("sheet visibility");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("visibility.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        let workbook = r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="shown" sheetId="1" r:id="rId1"/><sheet name="secret" sheetId="2" state="hidden" r:id="rId2"/></sheets></workbook>"#;
        zip.start_file("xl/workbook.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(workbook.as_bytes()).unwrap();
        zip.finish().unwrap();
        let sheets = xlsx_sheet_visibility(&path).unwrap();
        assert_eq!(sheets.len(), 2);
        assert_eq!(sheets[0].name, "shown");
        assert_eq!(sheets[0].state, "visible");
        assert_eq!(sheets[1].name, "secret");
        assert_eq!(sheets[1].state, "hidden");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn merged_ranges_can_be_set_after_export() {
        let dir = temp_path("merged postprocess");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("merged-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["title".into(), "value".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_merge_cells(&path, &["A1:B1".to_string()]).unwrap();
        let ranges = xlsx_merged_ranges(&path, None).unwrap();
        assert_eq!(ranges, vec!["A1:B1".to_string()]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn print_area_can_be_set_after_export() {
        let dir = temp_path("print area writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("print-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_print_area(&path, "A1:C9").unwrap();
        let layout = xlsx_print_layout(&path, None).unwrap();
        assert_eq!(layout.print_area.as_deref(), Some("one!A1:C9"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn page_margins_can_be_set_after_export() {
        let dir = temp_path("margins writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("margins-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let margins = PageMargins {
            left: 0.5,
            right: 0.6,
            top: 0.7,
            bottom: 0.8,
            header: 0.2,
            footer: 0.25,
        };
        xlsx_set_page_margins(&path, &margins).unwrap();
        let layout = xlsx_print_layout(&path, None).unwrap();
        let read_back = layout.margins.expect("margins");
        assert!((read_back.left - 0.5).abs() < 1e-9);
        assert!((read_back.right - 0.6).abs() < 1e-9);
        assert!((read_back.footer - 0.25).abs() < 1e-9);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn print_area_and_margins_are_read_back() {
        let dir = temp_path("print layout");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("print.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets><definedNames><definedName name="_xlnm.Print_Area" localSheetId="0">one!$A$1:$C$9</definedName></definedNames></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let layout = xlsx_print_layout(&path, None).unwrap();
        assert_eq!(layout.print_area.as_deref(), Some("one!$A$1:$C$9"));
        let margins = layout.margins.expect("margins");
        assert!((margins.left - 0.7).abs() < 1e-9);
        assert!((margins.top - 0.75).abs() < 1e-9);
        assert!((margins.header - 0.3).abs() < 1e-9);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn page_setup_can_be_set_after_export() {
        let dir = temp_path("page setup writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("setup-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let setup = PageSetupInfo {
            orientation: Some("landscape".to_string()),
            paper_size: Some(9),
            fit_to_width: Some(1),
            fit_to_height: None,
            scale: Some(90),
        };
        xlsx_set_page_setup(&path, &setup).unwrap();
        let read_back = xlsx_page_setup(&path, None).unwrap();
        assert_eq!(read_back.orientation.as_deref(), Some("landscape"));
        assert_eq!(read_back.paper_size, Some(9));
        assert_eq!(read_back.fit_to_width, Some(1));
        assert_eq!(read_back.scale, Some(90));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn header_footer_can_be_set_after_export() {
        let dir = temp_path("header footer writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hf-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let info = HeaderFooterInfo {
            odd_header: Some("&C report".to_string()),
            odd_footer: Some("&L csvx".to_string()),
            even_header: Some("even".to_string()),
            even_footer: None,
            first_header: None,
            first_footer: None,
        };
        xlsx_set_header_footer(&path, &info).unwrap();
        let read_back = xlsx_header_footer(&path, None).unwrap();
        assert_eq!(read_back.odd_header.as_deref(), Some("&C report"));
        assert_eq!(read_back.odd_footer.as_deref(), Some("&L csvx"));
        assert_eq!(read_back.even_header.as_deref(), Some("even"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn row_outlines_can_be_set_after_export() {
        let dir = temp_path("outline writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("outline-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()], vec!["2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let groups = vec![
            OutlineGroup {
                index: "2".to_string(),
                level: 1,
                hidden: true,
                collapsed: false,
            },
            OutlineGroup {
                index: "3".to_string(),
                level: 2,
                hidden: false,
                collapsed: false,
            },
        ];
        xlsx_set_row_outlines(&path, &groups).unwrap();
        let outline = xlsx_outline(&path, None).unwrap();
        assert_eq!(outline.rows.len(), 2);
        assert_eq!(outline.rows[0].index, "2");
        assert!(outline.rows[0].hidden);
        assert_eq!(outline.rows[1].index, "3");
        assert_eq!(outline.rows[1].level, 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_tab_colors_can_be_set_after_export() {
        let dir = temp_path("tab colors writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tabs-set.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_formats(&path, &sheets, &[Vec::new(), Vec::new()]).unwrap();
        xlsx_set_sheet_tab_colors(
            &path,
            &[
                SheetTabColor {
                    sheet: "one".to_string(),
                    color: Some("FF00FF00".to_string()),
                },
                SheetTabColor {
                    sheet: "two".to_string(),
                    color: Some("FFFF0000".to_string()),
                },
            ],
        )
        .unwrap();
        let colors = xlsx_sheet_tab_colors(&path).unwrap();
        assert_eq!(colors[0].color.as_deref(), Some("FF00FF00"));
        assert_eq!(colors[1].color.as_deref(), Some("FFFF0000"));
        xlsx_set_sheet_tab_colors(
            &path,
            &[SheetTabColor {
                sheet: "one".to_string(),
                color: None,
            }],
        )
        .unwrap();
        let cleared = xlsx_sheet_tab_colors(&path).unwrap();
        assert_eq!(cleared[0].color, None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn comments_can_be_set_after_export() {
        let dir = temp_path("comments writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("comments-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let comments = vec![
            CellComment {
                sheet: "one".to_string(),
                cell: "A1".to_string(),
                author: Some("Alice".to_string()),
                text: "first note".to_string(),
            },
            CellComment {
                sheet: "one".to_string(),
                cell: "A2".to_string(),
                author: Some("Alice".to_string()),
                text: "second note".to_string(),
            },
        ];
        xlsx_set_comments(&path, &comments).unwrap();
        let read_back = xlsx_comments(&path, None).unwrap();
        assert_eq!(read_back.len(), 2);
        assert_eq!(read_back[0].author.as_deref(), Some("Alice"));
        assert_eq!(read_back[0].text, "first note");
        assert_eq!(read_back[1].cell, "A2");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_hyperlinks_can_be_set_after_export() {
        let dir = temp_path("hyperlinks writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("links-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let links = vec![
            CellHyperlink {
                cell: "A1".to_string(),
                target: "https://example.com/docs".to_string(),
                display: Some("docs".to_string()),
                internal: false,
            },
            CellHyperlink {
                cell: "A2".to_string(),
                target: "one!A1".to_string(),
                display: None,
                internal: true,
            },
        ];
        xlsx_set_hyperlinks(&path, &links).unwrap();
        let read_back = xlsx_hyperlinks(&path, None).unwrap();
        assert_eq!(read_back.len(), 2);
        assert_eq!(read_back[0].target, "https://example.com/docs");
        assert!(!read_back[0].internal);
        assert_eq!(read_back[0].display.as_deref(), Some("docs"));
        assert_eq!(read_back[1].target, "one!A1");
        assert!(read_back[1].internal);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn defined_names_can_be_set_after_export() {
        let dir = temp_path("defined names writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("names-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_defined_name(&path, "Data", "one!$A$1:$B$2", None).unwrap();
        xlsx_set_defined_name(&path, "Local", "one!$A$2", Some("one")).unwrap();
        let names = xlsx_defined_names(&path).unwrap();
        assert_eq!(names.len(), 2);
        assert_eq!(names[0].name, "Local");
        assert_eq!(names[0].scope.as_deref(), Some("one"));
        assert_eq!(names[1].name, "Data");
        assert_eq!(names[1].value, "one!$A$1:$B$2");
        xlsx_set_defined_name(&path, "Data", "one!$C$1:$D$4", None).unwrap();
        let names = xlsx_defined_names(&path).unwrap();
        let data: Vec<_> = names.iter().filter(|entry| entry.name == "Data").collect();
        assert_eq!(data.len(), 1);
        assert_eq!(data[0].value, "one!$C$1:$D$4");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rows_and_columns_can_be_hidden_after_export() {
        let dir = temp_path("hidden lines writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hidden-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into(), "name".into()],
            rows: vec![vec!["1".into(), "a".into()], vec!["2".into(), "b".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_hidden_lines(&path, &[2], &["B".to_string()]).unwrap();
        let hidden = xlsx_hidden_layout(&path, None).unwrap();
        assert!(hidden.rows.contains(&2));
        assert!(hidden.columns.iter().any(|column| column == "B"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn charts_can_be_added_after_export() {
        let dir = temp_path("chart writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chart-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["month".into(), "sales".into()],
            rows: vec![
                vec!["Jan".into(), "10".into()],
                vec!["Feb".into(), "20".into()],
            ],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Sales".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        let charts = xlsx_charts(&path, None).unwrap();
        assert_eq!(charts.len(), 1);
        assert_eq!(charts[0].kind, "bar");
        assert_eq!(charts[0].title.as_deref(), Some("Sales"));
        assert_eq!(charts[0].series.len(), 1);
        assert_eq!(charts[0].series[0], "one!$B$2:$B$3");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn theme_can_be_set_after_export() {
        let dir = temp_path("theme writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("theme-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_theme(&path).is_err());
        let theme = ThemeInfo {
            name: "csvx".to_string(),
            colors: vec![ThemeColor {
                slot: "accent1".to_string(),
                rgb: "FF0000".to_string(),
            }],
            major_font: Some("Arial".to_string()),
            minor_font: Some("Verdana".to_string()),
        };
        xlsx_set_theme(&path, &theme).unwrap();
        let read_back = xlsx_theme(&path).unwrap();
        assert_eq!(read_back.name, "csvx");
        assert!(read_back
            .colors
            .iter()
            .any(|color| color.slot == "accent1" && color.rgb == "FF0000"));
        assert_eq!(read_back.major_font.as_deref(), Some("Arial"));
        assert_eq!(read_back.minor_font.as_deref(), Some("Verdana"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_border_can_be_set_after_export() {
        let dir = temp_path("border writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("border-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_border(&path, &["A1".to_string()], "thin", "FF0000").unwrap();
        let styles = xlsx_cell_styles(&path, None, &["A1".to_string()]).unwrap();
        assert!(styles[0].border);
        assert_eq!(styles[0].border_style.as_deref(), Some("thin"));
        assert_eq!(styles[0].border_color.as_deref(), Some("FF0000"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn font_color_can_be_set_after_export() {
        let dir = temp_path("font color writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("font-color.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_font_color(&path, &["A1".to_string()], "FF0000").unwrap();
        let styles = xlsx_cell_styles(&path, None, &["A1".to_string()]).unwrap();
        assert_eq!(styles[0].color.as_deref(), Some("FF0000"));
        assert_eq!(styles[0].font.as_deref(), Some("Calibri"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_styles_can_be_set_after_export() {
        let dir = temp_path("cell styles writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("styles-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_styles(
            &path,
            &[CellStyleSpec {
                cell: "A1".to_string(),
                font: Some("Arial".to_string()),
                bold: true,
                italic: false,
                fill: Some("FFFF00".to_string()),
                border: true,
            }],
        )
        .unwrap();
        let styles = xlsx_cell_styles(&path, None, &["A1".to_string()]).unwrap();
        assert_eq!(styles[0].font.as_deref(), Some("Arial"));
        assert!(styles[0].bold);
        assert_eq!(styles[0].fill.as_deref(), Some("FFFF00"));
        assert!(styles[0].border);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_alignment_can_be_set_after_export() {
        let dir = temp_path("cell alignment writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("alignment-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_alignment(
            &path,
            &[CellAlignmentSpec {
                cell: "A1".to_string(),
                horizontal: Some("center".to_string()),
                vertical: Some("top".to_string()),
                wrap: true,
            }],
        )
        .unwrap();
        let rows = xlsx_cell_alignment(&path, None, &["A1".to_string()]).unwrap();
        assert_eq!(rows[0].horizontal.as_deref(), Some("center"));
        assert_eq!(rows[0].vertical.as_deref(), Some("top"));
        assert!(rows[0].wrap);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_alignment_is_read_back() {
        let dir = temp_path("cell alignment");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("alignment.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1"><v>1</v></c><c r="B1" s="0"><v>2</v></c></row></sheetData></worksheet>"#,
            ),
            (
                "xl/styles.xml",
                r#"<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/><xf numFmtId="0" fontId="0" fillId="0" borderId="0" applyAlignment="1"><alignment horizontal="center" vertical="top" wrapText="1"/></xf></cellXfs></styleSheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let rows = xlsx_cell_alignment(&path, None, &["A1".to_string(), "B1".to_string()]).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].horizontal.as_deref(), Some("center"));
        assert_eq!(rows[0].vertical.as_deref(), Some("top"));
        assert!(rows[0].wrap);
        assert_eq!(rows[1].horizontal, None);
        assert!(!rows[1].wrap);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_styles_are_read_back() {
        let dir = temp_path("cell styles");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("styles.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1"><v>1</v></c><c r="B1"><v>2</v></c></row></sheetData></worksheet>"#,
            ),
            (
                "xl/styles.xml",
                r#"<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><i/><sz val="12"/><color rgb="FFFF0000"/><name val="Arial"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFFFFF00"/></patternFill></fill></fills><borders count="2"><border><left/><right/><top/><bottom/></border><border><left style="thin"><color rgb="FF000000"/></left><right style="thin"/><top style="thin"/><bottom style="thin"/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/><xf numFmtId="0" fontId="1" fillId="1" borderId="1"/></cellXfs></styleSheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let styles = xlsx_cell_styles(&path, None, &["A1".to_string(), "B1".to_string()]).unwrap();
        assert_eq!(styles.len(), 2);
        assert_eq!(styles[0].font.as_deref(), Some("Arial"));
        assert!(styles[0].bold);
        assert!(styles[0].italic);
        assert_eq!(styles[0].fill.as_deref(), Some("FFFFFF00"));
        assert!(styles[0].border);
        assert_eq!(styles[1].font.as_deref(), Some("Calibri"));
        assert!(!styles[1].bold);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheets_can_be_deleted() {
        let dir = temp_path("sheet delete");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("delete.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_formats(&path, &sheets, &[Vec::new(), Vec::new()]).unwrap();
        xlsx_delete_sheet(&path, "two").unwrap();
        assert_eq!(xlsx_sheet_names(&path).unwrap(), vec!["one"]);
        assert!(xlsx_delete_sheet(&path, "one").is_err());
        assert!(xlsx_delete_sheet(&path, "missing").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheets_can_be_renamed() {
        let dir = temp_path("sheet rename");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rename.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/><sheet name="two" sheetId="2" r:id="rId2"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
            ),
            (
                "xl/worksheets/sheet2.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>two!$A$1</f></c></row></sheetData></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        xlsx_rename_sheet(&path, "two", "beta").unwrap();
        assert_eq!(xlsx_sheet_names(&path).unwrap(), vec!["one", "beta"]);
        let file = std::fs::File::open(&path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet2.xml").unwrap();
        assert!(sheet.contains("'beta'!$A$1"), "{sheet}");
        assert!(xlsx_rename_sheet(&path, "beta", "one").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn hidden_sheets_can_all_be_shown() {
        let dir = temp_path("show all");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("show.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_formats(&path, &sheets, &[Vec::new(), Vec::new()]).unwrap();
        xlsx_hide_sheets(&path, &["one".to_string(), "two".to_string()]).unwrap();
        assert!(xlsx_sheet_visibility(&path)
            .unwrap()
            .iter()
            .all(|entry| entry.state != "visible"));
        xlsx_show_all_sheets(&path).unwrap();
        assert!(xlsx_sheet_visibility(&path)
            .unwrap()
            .iter()
            .all(|entry| entry.state == "visible"));
        assert!(xlsx_show_all_sheets(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn tab_colors_can_be_cleared() {
        let dir = temp_path("tab clear");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tabs.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_formats(&path, &sheets, &[Vec::new(), Vec::new()]).unwrap();
        xlsx_set_sheet_tab_colors(
            &path,
            &[
                SheetTabColor {
                    sheet: "one".to_string(),
                    color: Some("FFFF0000".to_string()),
                },
                SheetTabColor {
                    sheet: "two".to_string(),
                    color: Some("FF00FF00".to_string()),
                },
            ],
        )
        .unwrap();
        assert_eq!(
            xlsx_sheet_tab_colors(&path).unwrap(),
            vec![
                SheetTabColor {
                    sheet: "one".to_string(),
                    color: Some("FFFF0000".to_string()),
                },
                SheetTabColor {
                    sheet: "two".to_string(),
                    color: Some("FF00FF00".to_string()),
                },
            ]
        );
        xlsx_clear_sheet_tab_colors(&path).unwrap();
        assert!(xlsx_sheet_tab_colors(&path)
            .unwrap()
            .iter()
            .all(|entry| entry.color.is_none()));
        assert!(xlsx_clear_sheet_tab_colors(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn active_sheet_can_be_set() {
        let dir = temp_path("active sheet");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("active.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_formats(&path, &sheets, &[Vec::new(), Vec::new()]).unwrap();
        assert_eq!(xlsx_active_sheet(&path).unwrap().as_deref(), Some("one"));
        xlsx_set_active_sheet(&path, "two").unwrap();
        assert_eq!(xlsx_active_sheet(&path).unwrap().as_deref(), Some("two"));
        xlsx_set_active_sheet(&path, "one").unwrap();
        assert_eq!(xlsx_active_sheet(&path).unwrap().as_deref(), Some("one"));
        assert!(xlsx_set_active_sheet(&path, "missing").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheets_can_be_copied() {
        let dir = temp_path("sheet copy");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("copy.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_formats(&path, &sheets, &[Vec::new(), Vec::new()]).unwrap();
        xlsx_copy_sheet(&path, "one", "copy").unwrap();
        assert_eq!(xlsx_sheet_names(&path).unwrap(), vec!["one", "two", "copy"]);
        let file = std::fs::File::open(&path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let source = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        let copied = read_entry(&mut archive, "xl/worksheets/sheet3.xml").unwrap();
        assert_eq!(source, copied);
        assert!(xlsx_copy_sheet(&path, "one", "two").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheets_can_be_reordered() {
        let dir = temp_path("sheet order");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("order.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["2".into()]],
            },
            Sheet {
                name: "three".to_string(),
                headers: vec!["v".into()],
                rows: vec![vec!["3".into()]],
            },
        ];
        write_sheets_with_formats(&path, &sheets, &[Vec::new(), Vec::new(), Vec::new()]).unwrap();
        assert_eq!(
            xlsx_sheet_names(&path).unwrap(),
            vec!["one", "two", "three"]
        );
        xlsx_move_sheet(&path, "three", 1).unwrap();
        assert_eq!(
            xlsx_sheet_names(&path).unwrap(),
            vec!["three", "one", "two"]
        );
        assert!(xlsx_move_sheet(&path, "missing", 1).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn theme_palette_is_read_back() {
        let dir = temp_path("theme");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("theme.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rIdTheme" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
            ),
            (
                "xl/theme/theme1.xml",
                r#"<?xml version="1.0"?><a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1></a:clrScheme><a:fontScheme name="Office"><a:majorFont><a:latin typeface="Calibri Light"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let theme = xlsx_theme(&path).unwrap();
        assert_eq!(theme.name, "Office");
        assert!(theme
            .colors
            .iter()
            .any(|color| color.slot == "dk1" && color.rgb == "000000"));
        assert!(theme
            .colors
            .iter()
            .any(|color| color.slot == "accent1" && color.rgb == "4472C4"));
        assert_eq!(theme.major_font.as_deref(), Some("Calibri Light"));
        assert_eq!(theme.minor_font.as_deref(), Some("Calibri"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_formula_can_be_cleared() {
        let dir = temp_path("clear formula");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clear-formula.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_formula(&path, "A2", "SUM(A1:A2)").unwrap();
        assert_eq!(xlsx_formulas(&path, None).unwrap().len(), 1);
        xlsx_clear_cell_formula(&path, "A2").unwrap();
        assert!(xlsx_formulas(&path, None).unwrap().is_empty());
        assert!(xlsx_clear_cell_formula(&path, "A2").is_err());
        assert!(xlsx_clear_cell_formula(&path, "Z1").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_values_can_be_read() {
        let dir = temp_path("read values");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("values.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let values = xlsx_cell_values(&path, None).unwrap();
        assert!(values
            .iter()
            .any(|entry| entry.cell == "A1" && entry.value == "a"));
        assert!(values
            .iter()
            .any(|entry| entry.cell == "A2" && entry.value == "1"));
        assert!(xlsx_cell_values(&path, Some("missing")).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rows_can_be_inserted() {
        let dir = temp_path("insert rows");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("insertrows.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()], vec!["2".into()], vec!["3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_insert_rows(&path, 2).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(xml.contains(r#"<row r="2"/>"#), "{xml}");
        assert!(xml.contains(r#"<c r="A3""#), "{xml}");
        assert!(xml.contains(r#"<c r="A4""#), "{xml}");
        assert!(!xml.contains(r#"<c r="A2""#), "{xml}");
        assert!(xlsx_insert_rows(&path, 0).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn column_can_be_deleted() {
        let dir = temp_path("delete column");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("deletecol.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_delete_column(&path, 1).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(xml.contains(r#"<c r="A1""#), "{xml}");
        assert!(xml.contains(">b<"), "{xml}");
        assert!(!xml.contains(r#"<c r="B1""#), "{xml}");
        assert!(xlsx_delete_column(&path, 0).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_number_format_can_be_set() {
        let dir = temp_path("numfmt");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("numfmt.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_number_format(&path, &["A2".to_string()], "0.00").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let styles = read_entry(&mut archive, "xl/styles.xml").unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(styles.contains("numFmtId=\"2\""), "{styles}");
        assert!(sheet.contains(r#"<c s="3" r="A2""#), "{sheet}");
        let dir2 = temp_path("numfmt custom");
        std::fs::create_dir_all(&dir2).unwrap();
        let custom = dir2.join("custom.xlsx");
        write_sheets_with_formats(&custom, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_number_format(&custom, &["A2".to_string()], "0.000").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&custom).unwrap()).unwrap();
        let styles = read_entry(&mut archive, "xl/styles.xml").unwrap();
        assert!(styles.contains("formatCode=\"0.000\""), "{styles}");
        std::fs::remove_dir_all(dir).ok();
        std::fs::remove_dir_all(dir2).ok();
    }

    #[test]
    fn auto_filter_can_be_set() {
        let dir = temp_path("autofilter");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("filter.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_auto_filter(&path, "A1:B2").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert_eq!(xml.matches("<autoFilter").count(), 1, "{xml}");
        assert!(xml.contains("ref=\"A1:B2\""), "{xml}");
        assert!(xlsx_set_auto_filter(&path, "A").is_err());
        xlsx_clear_auto_filter(&path).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let cleared = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(!cleared.contains("<autoFilter"), "{cleared}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_font_name_can_be_set() {
        let dir = temp_path("font name");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("font.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_font_name(&path, &["A2".to_string()], "Arial").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let styles = read_entry(&mut archive, "xl/styles.xml").unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(styles.contains("name val=\"Arial\""), "{styles}");
        assert!(sheet.contains(r#"<c s="#), "{sheet}");
        assert!(xlsx_set_cell_font_name(&path, &["A2".to_string()], " ").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rows_can_be_deleted() {
        let dir = temp_path("delete rows");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("delete.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()], vec!["2".into()], vec!["3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_delete_rows(&path, &[2]).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(!xml.contains(r#"<row r="4""#), "{xml}");
        assert!(xml.contains(r#"<c r="A2""#), "{xml}");
        assert!(xml.contains(r#"<c r="A3""#), "{xml}");
        assert!(!xml.contains(r#"<c r="A4""#), "{xml}");
        assert!(xlsx_delete_rows(&path, &[0]).is_err());
        assert!(xlsx_delete_rows(&path, &[99]).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_value_can_be_set() {
        let dir = temp_path("set value");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("value.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_cell_formula(&path, "A2", "1+1").unwrap();
        xlsx_set_cell_value(&path, "A2", "hello & <world>").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(xml.contains("hello &amp; &lt;world&gt;"), "{xml}");
        assert!(!xml.contains("<f>1+1</f>"), "{xml}");
        assert!(xlsx_formulas(&path, None).unwrap().is_empty());
        assert!(xlsx_set_cell_value(&path, "Z9", "x").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_formula_can_be_set() {
        let dir = temp_path("set formula");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("formula.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_formulas(&path, None).unwrap().is_empty());
        xlsx_set_cell_formula(&path, "A2", "SUM(A1:A2)").unwrap();
        let formulas = xlsx_formulas(&path, None).unwrap();
        assert_eq!(formulas.len(), 1);
        assert_eq!(formulas[0].cell, "A2");
        assert_eq!(formulas[0].formula, "SUM(A1:A2)");
        assert!(xlsx_set_cell_formula(&path, "A2", "=BAD").is_err());
        assert!(xlsx_set_cell_formula(&path, "Z99", "1+1").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_trendline_can_be_added() {
        let dir = temp_path("chart trend");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("trend.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "line".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_add_chart_trendline(&path, "Chart 1", 1, "linear").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(
            chart.contains("<c:trendlineType val=\"linear\"/>"),
            "{chart}"
        );
        xlsx_add_chart_trendline(&path, "Chart 1", 1, "none").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(!chart.contains("<c:trendline>"), "{chart}");
        assert!(xlsx_add_chart_trendline(&path, "Chart 1", 1, "sinusoid").is_err());
        assert!(xlsx_add_chart_trendline(&path, "Chart 1", 2, "linear").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_data_label_format_can_be_set() {
        let dir = temp_path("chart label format");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("labelformat.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_data_label_format(&path, "Chart 1", 1, "0.00%").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:dLbls>"), "{chart}");
        assert!(chart.contains("formatCode=\"0.00%\""), "{chart}");
        assert!(xlsx_set_chart_data_label_format(&path, "Chart 1", 1, "").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_axis_color_can_be_set() {
        let dir = temp_path("chart axis color");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("axiscolor.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_axis_color(&path, "Chart 1", "x", "111111").unwrap();
        xlsx_set_chart_axis_color(&path, "Chart 1", "y", "222222").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let cat = chart.find("<c:catAx").unwrap();
        let cat_end = chart[cat..].find("</c:catAx>").unwrap();
        let cat_block = &chart[cat..cat + cat_end];
        assert!(cat_block.contains("srgbClr val=\"111111\""), "{cat_block}");
        let val = chart.find("<c:valAx").unwrap();
        let val_end = chart[val..].find("</c:valAx>").unwrap();
        let val_block = &chart[val..val + val_end];
        assert!(val_block.contains("srgbClr val=\"222222\""), "{val_block}");
        assert!(xlsx_set_chart_axis_color(&path, "Chart 1", "z", "111111").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_title_color_can_be_set() {
        let dir = temp_path("chart title color");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("titlecolor.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_title_color(&path, "Chart 1", "102030").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let title = chart.find("<c:title").unwrap();
        let block = &chart[title..];
        assert!(block.contains("<c:txPr>"), "{block}");
        assert!(block.contains("srgbClr val=\"102030\""), "{block}");
        assert!(xlsx_set_chart_title_color(&path, "Chart 1", "blue").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_legend_color_can_be_set() {
        let dir = temp_path("chart legend color");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("legendcolor.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_legend(&path, "Chart 1", "bottom").unwrap();
        xlsx_set_chart_legend_color(&path, "Chart 1", "654321").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let legend = chart.find("<c:legend").unwrap();
        let block = &chart[legend..];
        assert!(block.contains("<c:txPr>"), "{block}");
        assert!(block.contains("srgbClr val=\"654321\""), "{block}");
        assert!(xlsx_set_chart_legend_color(&path, "Chart 1", "red").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_area_border_can_be_set() {
        let dir = temp_path("chart area border");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("area.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_area_border(&path, "Chart 1", "123456").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let close = chart.rfind("</c:chart>").unwrap();
        let space = chart.rfind("</c:chartSpace>").unwrap();
        let tail = &chart[close..space];
        assert!(tail.contains("<c:spPr>"), "{tail}");
        assert!(tail.contains("srgbClr val=\"123456\""), "{tail}");
        assert!(xlsx_set_chart_area_border(&path, "Chart 1", "red").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_error_bars_can_be_set() {
        let dir = temp_path("chart errbars");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("errbars.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_error_bars(&path, "Chart 1", 1, 2.5).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:errBars>"), "{chart}");
        assert!(chart.contains("<c:val val=\"2.5\"/>"), "{chart}");
        assert!(xlsx_set_chart_error_bars(&path, "Chart 1", 1, 0.0).is_err());
        assert!(xlsx_set_chart_error_bars(&path, "Chart 1", 2, 2.5).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_plot_border_can_be_set() {
        let dir = temp_path("chart plot border");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("border.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_plot_area_color(&path, "Chart 1", "DDEEFF").unwrap();
        xlsx_set_chart_plot_border(&path, "Chart 1", "FF0000").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let plot = chart.find("<c:plotArea").unwrap();
        let block = &chart[plot..];
        assert!(block.contains("DDEEFF"), "{block}");
        assert!(block.contains("<a:ln>"), "{block}");
        assert!(block.contains("srgbClr val=\"FF0000\""), "{block}");
        assert!(xlsx_set_chart_plot_border(&path, "Chart 1", "red").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_data_label_color_can_be_set() {
        let dir = temp_path("chart label color");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("labelcolor.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_data_label_color(&path, "Chart 1", 1, "112233").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:txPr>"), "{chart}");
        assert!(chart.contains("srgbClr val=\"112233\""), "{chart}");
        assert!(xlsx_set_chart_data_label_color(&path, "Chart 1", 1, "navy").is_err());
        assert!(xlsx_set_chart_data_label_color(&path, "Chart 1", 2, "112233").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_data_label_position_can_be_set() {
        let dir = temp_path("chart label pos");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("label.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_data_label_position(&path, "Chart 1", 1, "outside-end").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:dLblPos val=\"outEnd\"/>"), "{chart}");
        assert!(chart.contains("<c:showVal val=\"1\"/>"), "{chart}");
        xlsx_set_chart_data_label_position(&path, "Chart 1", 1, "center").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:dLblPos val=\"ctr\"/>"), "{chart}");
        assert!(!chart.contains("outEnd"), "{chart}");
        assert!(xlsx_set_chart_data_label_position(&path, "Chart 1", 1, "sideways").is_err());
        assert!(xlsx_set_chart_data_label_position(&path, "Chart 1", 2, "center").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_gridline_dash_can_be_set() {
        let dir = temp_path("chart grid dash");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dash.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_gridline_color(&path, "Chart 1", "y", "00AA00").unwrap();
        xlsx_set_chart_gridline_dash(&path, "Chart 1", "y", "dash").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let val = chart.find("<c:valAx").unwrap();
        let val_end = chart[val..].find("</c:valAx>").unwrap();
        let block = &chart[val..val + val_end];
        assert!(block.contains("<a:prstDash val=\"dash\"/>"), "{block}");
        assert!(block.contains("00AA00"), "{block}");
        xlsx_set_chart_gridline_dash(&path, "Chart 1", "y", "dot").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<a:prstDash val=\"dot\"/>"), "{chart}");
        assert!(!chart.contains("val=\"dash\""), "{chart}");
        assert!(xlsx_set_chart_gridline_dash(&path, "Chart 1", "y", "zigzag").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_gridline_color_can_be_set() {
        let dir = temp_path("chart grid color");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("grid.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_gridline_color(&path, "Chart 1", "y", "FF0000").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let val = chart.find("<c:valAx").unwrap();
        let val_end = chart[val..].find("</c:valAx>").unwrap();
        let block = &chart[val..val + val_end];
        assert!(block.contains("<c:majorGridlines>"), "{block}");
        assert!(block.contains("srgbClr val=\"FF0000\""), "{block}");
        assert!(xlsx_set_chart_gridline_color(&path, "Chart 1", "z", "FF0000").is_err());
        assert!(xlsx_set_chart_gridline_color(&path, "Chart 1", "y", "red").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_axis_crosses_can_be_set() {
        let dir = temp_path("chart crosses");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("crosses.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_axis_crosses(&path, "Chart 1", "x", "max").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let cat = chart.find("<c:catAx").unwrap();
        let cat_end = chart[cat..].find("</c:catAx>").unwrap();
        assert!(
            chart[cat..cat + cat_end].contains("<c:crosses val=\"max\"/>"),
            "{chart}"
        );
        xlsx_set_chart_axis_crosses(&path, "Chart 1", "y", "min").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:crosses val=\"min\"/>"), "{chart}");
        assert!(xlsx_set_chart_axis_crosses(&path, "Chart 1", "z", "max").is_err());
        assert!(xlsx_set_chart_axis_crosses(&path, "Chart 1", "x", "left").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_invert_negative_can_be_set() {
        let dir = temp_path("chart invert");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("invert.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "-3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_invert_negative(&path, "Chart 1", 1, true).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:invertIfNegative val=\"1\"/>"), "{chart}");
        xlsx_set_chart_invert_negative(&path, "Chart 1", 1, false).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:invertIfNegative val=\"0\"/>"), "{chart}");
        assert!(xlsx_set_chart_invert_negative(&path, "Chart 1", 2, true).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_marker_can_be_set() {
        let dir = temp_path("chart marker");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("marker.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "line".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_marker(&path, "Chart 1", 1, "circle").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:symbol val=\"circle\"/>"), "{chart}");
        xlsx_set_chart_marker(&path, "Chart 1", 1, "none").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(!chart.contains("<c:marker>"), "{chart}");
        assert!(xlsx_set_chart_marker(&path, "Chart 1", 1, "star").is_err());
        assert!(xlsx_set_chart_marker(&path, "Chart 1", 2, "circle").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_line_width_can_be_set() {
        let dir = temp_path("chart line width");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("width.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "line".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_line_width(&path, "Chart 1", 3).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<a:ln w=\"38100\""), "{chart}");
        xlsx_set_chart_line_width(&path, "Chart 1", 5).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<a:ln w=\"63500\""), "{chart}");
        assert!(!chart.contains("38100"), "{chart}");
        assert_eq!(chart.matches("<a:ln ").count(), 1, "{chart}");
        assert!(xlsx_set_chart_line_width(&path, "Chart 1", 60).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_smooth_can_be_toggled() {
        let dir = temp_path("chart smooth");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("smooth.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "line".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_smooth(&path, "Chart 1", true).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:smooth val=\"1\"/>"), "{chart}");
        xlsx_set_chart_smooth(&path, "Chart 1", false).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:smooth val=\"0\"/>"), "{chart}");
        let bar_dir = temp_path("chart smooth bar");
        std::fs::create_dir_all(&bar_dir).unwrap();
        let bar_path = bar_dir.join("bar.xlsx");
        write_sheets_with_formats(&bar_path, &sheets, &[Vec::new()]).unwrap();
        let bar_spec = ChartSpec {
            kind: "bar".to_string(),
            ..spec
        };
        xlsx_add_chart(&bar_path, &bar_spec).unwrap();
        assert!(xlsx_set_chart_smooth(&bar_path, "Chart 1", true).is_err());
        std::fs::remove_dir_all(dir).ok();
        std::fs::remove_dir_all(bar_dir).ok();
    }

    #[test]
    fn chart_bar_direction_can_be_set() {
        let dir = temp_path("chart bar dir");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dir.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_bar_direction(&path, "Chart 1", "horizontal").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:barDir val=\"bar\"/>"), "{chart}");
        xlsx_set_chart_bar_direction(&path, "Chart 1", "vertical").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:barDir val=\"col\"/>"), "{chart}");
        assert!(xlsx_set_chart_bar_direction(&path, "Chart 1", "diagonal").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_plot_area_color_can_be_set() {
        let dir = temp_path("chart plot color");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plot.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_plot_area_color(&path, "Chart 1", "DDEEFF").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let plot = chart.find("<c:plotArea").unwrap();
        assert!(chart[plot..].contains("srgbClr val=\"DDEEFF\""), "{chart}");
        xlsx_set_chart_plot_area_color(&path, "Chart 1", "FFFFFF").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("srgbClr val=\"FFFFFF\""), "{chart}");
        assert!(!chart.contains("DDEEFF"), "{chart}");
        assert!(xlsx_set_chart_plot_area_color(&path, "Chart 1", "XYZ").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_gap_width_can_be_set() {
        let dir = temp_path("chart gap");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("gap.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_gap_width(&path, "Chart 1", 150).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:gapWidth val=\"150\"/>"), "{chart}");
        xlsx_set_chart_gap_width(&path, "Chart 1", 250).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:gapWidth val=\"250\"/>"), "{chart}");
        assert_eq!(chart.matches("<c:gapWidth").count(), 1, "{chart}");
        assert!(xlsx_set_chart_gap_width(&path, "Chart 1", 600).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_overlap_can_be_set() {
        let dir = temp_path("chart overlap");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("overlap.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_overlap(&path, "Chart 1", 50).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:overlap val=\"50\"/>"), "{chart}");
        xlsx_set_chart_overlap(&path, "Chart 1", -25).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:overlap val=\"-25\"/>"), "{chart}");
        assert_eq!(chart.matches("<c:overlap").count(), 1, "{chart}");
        assert!(xlsx_set_chart_overlap(&path, "Chart 1", 200).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_axis_visibility_can_be_toggled() {
        let dir = temp_path("chart axis visible");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("visible.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_axis_visible(&path, "Chart 1", "y", false).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let val = chart.find("<c:valAx").unwrap();
        assert!(chart[val..].contains("<c:delete val=\"1\"/>"), "{chart}");
        xlsx_set_chart_axis_visible(&path, "Chart 1", "y", true).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let val = chart.find("<c:valAx").unwrap();
        assert!(chart[val..].contains("<c:delete val=\"0\"/>"), "{chart}");
        assert!(xlsx_set_chart_axis_visible(&path, "Chart 1", "z", true).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_tick_labels_can_be_positioned() {
        let dir = temp_path("chart ticks");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ticks.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_tick_labels(&path, "Chart 1", "y", "high").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let val = chart.find("<c:valAx").unwrap();
        assert!(
            chart[val..].contains("<c:tickLblPos val=\"high\"/>"),
            "{chart}"
        );
        assert!(xlsx_set_chart_tick_labels(&path, "Chart 1", "y", "middle").is_err());
        assert!(xlsx_set_chart_tick_labels(&path, "Chart 1", "z", "low").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_gridlines_can_be_toggled() {
        let dir = temp_path("chart gridlines");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("grid.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_gridlines(&path, "Chart 1", "y", false).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let val = chart.find("<c:valAx").unwrap();
        assert!(!chart[val..].contains("<c:majorGridlines"), "{chart}");
        xlsx_set_chart_gridlines(&path, "Chart 1", "y", true).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let val = chart.find("<c:valAx").unwrap();
        assert!(chart[val..].contains("<c:majorGridlines/>"), "{chart}");
        assert!(xlsx_set_chart_gridlines(&path, "Chart 1", "z", true).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_series_name_can_be_set() {
        let dir = temp_path("chart series name");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("names.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_series_name(&path, "Chart 1", 1, "Sales").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:v>Sales</c:v>"), "{chart}");
        assert!(xlsx_set_chart_series_name(&path, "Chart 1", 1, " ").is_err());
        assert!(xlsx_set_chart_series_name(&path, "Chart 1", 2, "Nope").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_type_can_be_switched() {
        let dir = temp_path("chart type");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("type.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_type(&path, "Chart 1", "line").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:lineChart>"), "{chart}");
        assert!(!chart.contains("<c:barChart>"), "{chart}");
        xlsx_set_chart_type(&path, "Chart 1", "bar").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:barDir val=\"col\"/>"), "{chart}");
        assert!(xlsx_set_chart_type(&path, "Chart 1", "pie").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_series_color_can_be_set() {
        let dir = temp_path("chart series color");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("colors.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_series_color(&path, "Chart 1", 1, "FF0000").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("srgbClr val=\"FF0000\""), "{chart}");
        assert!(xlsx_set_chart_series_color(&path, "Chart 1", 1, "ZZZ").is_err());
        assert!(xlsx_set_chart_series_color(&path, "Chart 1", 2, "00FF00").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_data_labels_can_be_toggled() {
        let dir = temp_path("chart labels");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("labels.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_data_labels(&path, "Chart 1", true).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:showVal val=\"1\"/>"), "{chart}");
        xlsx_set_chart_data_labels(&path, "Chart 1", false).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(!chart.contains("<c:dLbls"), "{chart}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_axis_titles_can_be_set() {
        let dir = temp_path("axis title");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("axis.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_axis_title(&path, "Chart 1", "x", "Categories").unwrap();
        xlsx_set_chart_axis_title(&path, "Chart 1", "y", "Values").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        let cat = chart.find("<c:catAx").unwrap();
        let cat_tail = &chart[cat..];
        assert!(cat_tail.contains("<a:t>Categories</a:t>"), "{chart}");
        assert!(cat_tail.contains("<a:t>Values</a:t>"), "{chart}");
        assert!(xlsx_set_chart_axis_title(&path, "Chart 1", "z", "Nope").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_legend_can_be_set() {
        let dir = temp_path("chart legend");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("legend.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()], vec!["2".into(), "3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let spec = ChartSpec {
            title: "Trend".to_string(),
            kind: "bar".to_string(),
            categories: "one!$A$2:$A$3".to_string(),
            series: vec!["one!$B$2:$B$3".to_string()],
        };
        xlsx_add_chart(&path, &spec).unwrap();
        xlsx_set_chart_legend(&path, "Chart 1", "bottom").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(chart.contains("<c:legendPos val=\"b\""), "{chart}");
        xlsx_set_chart_legend(&path, "Chart 1", "none").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let chart = read_entry(&mut archive, "xl/charts/chart1.xml").unwrap();
        assert!(!chart.contains("<c:legend"), "{chart}");
        assert!(xlsx_set_chart_legend(&path, "Chart 1", "middle").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn chart_title_can_be_set() {
        let dir = temp_path("chart title");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chart-title.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["k".into(), "v".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_chart(
            &path,
            &ChartSpec {
                title: "Old".to_string(),
                kind: "bar".to_string(),
                categories: "one!$A$2:$A$5".to_string(),
                series: vec!["one!$B$2:$B$5".to_string()],
            },
        )
        .unwrap();
        xlsx_set_chart_title(&path, "Chart 1", "New").unwrap();
        let charts = xlsx_charts(&path, None).unwrap();
        assert_eq!(charts[0].title.as_deref(), Some("New"));
        assert!(xlsx_set_chart_title(&path, "Chart 1", "  ").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn charts_can_be_resized() {
        let dir = temp_path("chart resize");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chart-resize.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["k".into(), "v".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_chart(
            &path,
            &ChartSpec {
                title: "T".to_string(),
                kind: "bar".to_string(),
                categories: "one!$A$2:$A$5".to_string(),
                series: vec!["one!$B$2:$B$5".to_string()],
            },
        )
        .unwrap();
        xlsx_resize_chart(&path, "Chart 1", 400, 300).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").unwrap();
        assert!(drawing.contains("cx=\"3810000\""), "{drawing}");
        assert!(drawing.contains("cy=\"2857500\""), "{drawing}");
        assert_eq!(xlsx_charts(&path, None).unwrap().len(), 1);
        assert!(xlsx_resize_chart(&path, "Chart 1", 0, 10).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn image_payload_can_be_replaced() {
        let dir = temp_path("image replace");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("replace.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let png = dir.join("logo.png");
        let first = [
            0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        std::fs::write(&png, first).unwrap();
        xlsx_add_image(&path, &png, "A1", 1, 1).unwrap();
        let name = xlsx_images(&path, None).unwrap()[0]
            .name
            .clone()
            .unwrap_or_default();
        let mut second = first;
        second[0x20] = 0xAB;
        let next = dir.join("next.png");
        std::fs::write(&next, second).unwrap();
        xlsx_replace_image(&path, &name, &next).unwrap();
        let images = xlsx_images(&path, None).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].media, "xl/media/image1.png");
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut stored = Vec::new();
        {
            let mut entry = archive.by_name("xl/media/image1.png").unwrap();
            std::io::Read::read_to_end(&mut entry, &mut stored).unwrap();
        }
        assert_eq!(stored, second);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn image_alt_text_can_be_set() {
        let dir = temp_path("image alt");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("alt.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let png = dir.join("logo.png");
        std::fs::write(
            &png,
            [
                0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49,
                0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00,
                0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54,
                0x78, 0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4,
                0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
            ],
        )
        .unwrap();
        xlsx_add_image(&path, &png, "A1", 1, 1).unwrap();
        let name = xlsx_images(&path, None).unwrap()[0]
            .name
            .clone()
            .unwrap_or_default();
        xlsx_set_image_alt_text(&path, &name, "Company logo").unwrap();
        assert_eq!(
            xlsx_image_alt_text(&path, &name).unwrap().as_deref(),
            Some("Company logo")
        );
        assert_eq!(xlsx_images(&path, None).unwrap().len(), 1);
        assert!(xlsx_set_image_alt_text(&path, &name, "  ").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn images_can_be_resized() {
        let dir = temp_path("image resize");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("resize.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let png = dir.join("logo.png");
        std::fs::write(
            &png,
            [
                0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49,
                0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00,
                0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54,
                0x78, 0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4,
                0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
            ],
        )
        .unwrap();
        xlsx_add_image(&path, &png, "A1", 1, 1).unwrap();
        let name = xlsx_images(&path, None).unwrap()[0]
            .name
            .clone()
            .unwrap_or_default();
        xlsx_resize_image(&path, &name, 100, 50).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").unwrap();
        assert!(drawing.contains("cx=\"952500\""), "{drawing}");
        assert!(drawing.contains("cy=\"476250\""), "{drawing}");
        assert_eq!(xlsx_images(&path, None).unwrap().len(), 1);
        assert!(xlsx_resize_image(&path, &name, 0, 10).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn charts_can_be_moved() {
        let dir = temp_path("chart move");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chart-move.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["k".into(), "v".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_chart(
            &path,
            &ChartSpec {
                title: "T".to_string(),
                kind: "bar".to_string(),
                categories: "one!$A$2:$A$5".to_string(),
                series: vec!["one!$B$2:$B$5".to_string()],
            },
        )
        .unwrap();
        xlsx_move_chart(&path, "Chart 1", "F3").unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let drawing = read_entry(&mut archive, "xl/drawings/drawing1.xml").unwrap();
        assert!(
            drawing.contains("<xdr:from><xdr:col>5</xdr:col>"),
            "{drawing}"
        );
        assert!(drawing.contains("<xdr:row>2</xdr:row>"), "{drawing}");
        assert_eq!(xlsx_charts(&path, None).unwrap().len(), 1);
        assert!(xlsx_move_chart(&path, "missing", "A1").is_err());
        assert!(xlsx_move_chart(&path, "Chart 1", "nope").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn charts_can_be_removed() {
        let dir = temp_path("chart remove");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chart-remove.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["k".into(), "v".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_chart(
            &path,
            &ChartSpec {
                title: "T".to_string(),
                kind: "bar".to_string(),
                categories: "one!$A$2:$A$5".to_string(),
                series: vec!["one!$B$2:$B$5".to_string()],
            },
        )
        .unwrap();
        assert_eq!(xlsx_charts(&path, None).unwrap().len(), 1);
        xlsx_remove_chart(&path, "Chart 1").unwrap();
        assert!(xlsx_charts(&path, None).unwrap().is_empty());
        assert!(xlsx_remove_chart(&path, "Chart 1").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn images_can_be_added_after_export() {
        let dir = temp_path("image writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("image-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let png = dir.join("logo.png");
        std::fs::write(
            &png,
            [
                0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
                0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
                0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
                0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
                0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
            ],
        )
        .unwrap();
        xlsx_add_image(&path, &png, "A1", 100, 50).unwrap();
        let images = xlsx_images(&path, None).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].name.as_deref(), Some("Picture 1"));
        assert_eq!(images[0].anchor.as_deref(), Some("A1"));
        assert_eq!(images[0].media, "xl/media/image1.png");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn text_edge_rule_can_be_added() {
        let dir = temp_path("text edge");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("edge.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["urgent".into()], vec!["later".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_text_edge_rule(&path, "A2:A3", "begins", "urg", "1122AA").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(sheet.contains("<cfRule type=\"beginsWith\""), "{sheet}");
        assert!(sheet.contains("LEFT(A2,3)"), "{sheet}");
        xlsx_add_text_edge_rule(&path, "A2:A3", "ends", "ter", "AA2211").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(sheet.contains("<cfRule type=\"endsWith\""), "{sheet}");
        assert!(sheet.contains("RIGHT(A2,3)"), "{sheet}");
        assert!(xlsx_add_text_edge_rule(&path, "A2:A3", "middle", "x", "1122AA").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn contains_text_rule_can_be_added() {
        let dir = temp_path("contains text");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("text.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["urgent".into()], vec!["later".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_contains_text_rule(&path, "A2:A3", "urgent", "FFAA00").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(sheet.contains("<cfRule type=\"containsText\""), "{sheet}");
        assert!(sheet.contains("text=\"urgent\""), "{sheet}");
        assert!(sheet.contains("SEARCH"), "{sheet}");
        assert!(xlsx_add_contains_text_rule(&path, "A2:A3", "", "FFAA00").is_err());
        assert!(xlsx_add_contains_text_rule(&path, "A2", "urgent", "FFAA00").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn above_average_rule_can_be_added() {
        let dir = temp_path("above average");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("avg.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()], vec!["2".into()], vec!["3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_above_average_rule(&path, "A2:A4", "AB12CD").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(sheet.contains("<cfRule type=\"aboveAverage\""), "{sheet}");
        assert!(sheet.contains("sqref=\"A2:A4\""), "{sheet}");
        let styles = read_entry(&mut archive, "xl/styles.xml").unwrap();
        assert!(styles.contains("FFAB12CD"), "{styles}");
        assert!(xlsx_add_above_average_rule(&path, "A2", "AB12CD").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn duplicate_rule_can_be_added() {
        let dir = temp_path("duplicate rule");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dup.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()], vec!["1".into()], vec!["2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_duplicate_rule(&path, "A2:A4", "00AA00").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(
            sheet.contains("<cfRule type=\"duplicateValues\""),
            "{sheet}"
        );
        assert!(sheet.contains("sqref=\"A2:A4\""), "{sheet}");
        let styles = read_entry(&mut archive, "xl/styles.xml").unwrap();
        assert!(styles.contains("FF00AA00"), "{styles}");
        assert!(xlsx_add_duplicate_rule(&path, "A2", "00AA00").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn top_n_format_can_be_added() {
        let dir = temp_path("top n");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("top.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()], vec!["2".into()], vec!["3".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_top10_format(&path, "A2:A4", 3, "FF0000").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let sheet = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(sheet.contains("<cfRule type=\"top10\""), "{sheet}");
        assert!(sheet.contains("rank=\"3\""), "{sheet}");
        let styles = read_entry(&mut archive, "xl/styles.xml").unwrap();
        assert!(styles.contains("patternType=\"solid\""), "{styles}");
        assert!(styles.contains("FFFF0000"), "{styles}");
        assert!(xlsx_add_top10_format(&path, "A2:A4", 0, "FF0000").is_err());
        assert!(xlsx_add_top10_format(&path, "A2", 3, "FF0000").is_err());
        assert!(xlsx_add_top10_format(&path, "A2:A4", 3, "red").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn icon_set_can_be_added() {
        let dir = temp_path("icon set");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("icons.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()], vec!["2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_icon_set(&path, "A2:A3", "3TrafficLights1").unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(xml.contains("<cfRule type=\"iconSet\""), "{xml}");
        assert!(xml.contains("iconSet=\"3TrafficLights1\""), "{xml}");
        assert!(xml.contains("sqref=\"A2:A3\""), "{xml}");
        assert!(xlsx_add_icon_set(&path, "A2:A3", "9Arrows").is_err());
        assert!(xlsx_add_icon_set(&path, "A2", "3Arrows").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn conditional_format_can_be_added_and_cleared() {
        let dir = temp_path("cf add");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cf-add.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["v".into()],
            rows: vec![vec!["1".into()], vec!["2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_conditional_format(&path, "A1:A2", "A1>0", "FF0000").unwrap();
        assert_eq!(xlsx_conditional_formats(&path, None).unwrap().len(), 1);
        xlsx_clear_conditional_formats(&path, "A1:A2").unwrap();
        assert!(xlsx_conditional_formats(&path, None).unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn conditional_formats_can_be_cleared() {
        let dir = temp_path("cf clear");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cf.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><conditionalFormatting sqref="A1:A5"><cfRule type="cellIs" dxfId="0" priority="1" operator="greaterThan" formula="A1&gt;0"/></conditionalFormatting></worksheet>"#,
            ),
            (
                "xl/styles.xml",
                r#"<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dxfs count="1"><dxf><font><color rgb="FFFF0000"/></font></dxf></dxfs></styleSheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let before = xlsx_conditional_formats(&path, None).unwrap();
        assert_eq!(before.len(), 1);
        xlsx_clear_conditional_formats(&path, "A1:A5").unwrap();
        assert!(xlsx_conditional_formats(&path, None).unwrap().is_empty());
        assert!(xlsx_clear_conditional_formats(&path, "A1:A5").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn merged_cells_can_be_unmerged() {
        let dir = temp_path("unmerge");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("unmerge.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_merge_cells(&path, &["A1:B1".to_string(), "A2:B2".to_string()]).unwrap();
        assert_eq!(
            xlsx_merged_ranges(&path, None).unwrap(),
            vec!["A1:B1", "A2:B2"]
        );
        xlsx_unmerge_cells(&path, "A1:B1").unwrap();
        assert_eq!(xlsx_merged_ranges(&path, None).unwrap(), vec!["A2:B2"]);
        xlsx_unmerge_cells(&path, "A2:B2").unwrap();
        assert!(xlsx_merged_ranges(&path, None).unwrap().is_empty());
        assert!(xlsx_unmerge_cells(&path, "A2:B2").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn images_can_be_moved() {
        let dir = temp_path("image move");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("image-move.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let png = dir.join("logo.png");
        std::fs::write(
            &png,
            [
                0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49,
                0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00,
                0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54,
                0x78, 0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4,
                0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
            ],
        )
        .unwrap();
        xlsx_add_image(&path, &png, "A1", 100, 50).unwrap();
        xlsx_move_image(&path, "Picture 1", "B3").unwrap();
        assert_eq!(
            xlsx_images(&path, None).unwrap()[0].anchor.as_deref(),
            Some("B3")
        );
        assert!(xlsx_move_image(&path, "missing", "C3").is_err());
        assert!(xlsx_move_image(&path, "Picture 1", "nope").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn images_can_be_removed() {
        let dir = temp_path("image remove");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("image-remove.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let png = dir.join("logo.png");
        std::fs::write(
            &png,
            [
                0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49,
                0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00,
                0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54,
                0x78, 0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4,
                0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
            ],
        )
        .unwrap();
        xlsx_add_image(&path, &png, "A1", 100, 50).unwrap();
        assert_eq!(xlsx_images(&path, None).unwrap().len(), 1);
        xlsx_remove_image(&path, "Picture 1").unwrap();
        assert!(xlsx_images(&path, None).unwrap().is_empty());
        assert!(xlsx_remove_image(&path, "Picture 1").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn tables_can_be_added_after_export() {
        let dir = temp_path("table writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("table-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["Name".into(), "Qty".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_table(
            &path,
            "Table1",
            "A1:B2",
            &["Name".to_string(), "Qty".to_string()],
        )
        .unwrap();
        let tables = xlsx_tables(&path, None).unwrap();
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].range, "A1:B2");
        assert_eq!(tables[0].columns, vec!["Name", "Qty"]);
        assert!(xlsx_add_table(&path, "Table2", "A1:B2", &["x".to_string()]).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pivot_caches_are_read_back() {
        let dir = temp_path("pivot cache read");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["Name".into(), "Value".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_pivot_caches(&path).unwrap().is_empty());
        xlsx_add_pivot_table(&path, "PivotTable1", "A5:B10", "A1:B3", "Name", "Value").unwrap();
        let caches = xlsx_pivot_caches(&path).unwrap();
        assert_eq!(caches.len(), 1);
        assert_eq!(caches[0].cache_id, 1);
        assert_eq!(caches[0].source_range, "A1:B3");
        assert_eq!(caches[0].fields, vec!["Name", "Value"]);
        assert_eq!(caches[0].record_count, 0);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pivot_tables_can_be_added_after_export() {
        let dir = temp_path("pivot writeback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pivot-set.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["Name".into(), "Value".into()],
            rows: vec![vec!["a".into(), "1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_pivot_table(&path, "PivotTable1", "A5:B10", "A1:B3", "Name", "Value").unwrap();
        let pivots = xlsx_pivot_tables(&path, None).unwrap();
        assert_eq!(pivots.len(), 1);
        assert_eq!(pivots[0].name, "PivotTable1");
        assert_eq!(pivots[0].range, "A5:B10");
        assert!(
            xlsx_add_pivot_table(&path, "PivotTable2", "A5:B10", "A1:B3", "Name", "Value").is_err()
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn print_titles_can_be_set() {
        let dir = temp_path("print titles");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("titles.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_print_titles(&path).unwrap().is_none());
        xlsx_set_print_titles(&path, "one!$1:$1").unwrap();
        assert_eq!(
            xlsx_print_titles(&path).unwrap().as_deref(),
            Some("one!$1:$1")
        );
        assert!(xlsx_set_print_titles(&path, "  ").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn defined_names_can_be_renamed() {
        let dir = temp_path("defined name rename");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rename.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_defined_name(&path, "alpha", "one!$A$1", None).unwrap();
        xlsx_set_defined_name(&path, "beta", "one!$B$1", None).unwrap();
        xlsx_rename_defined_name(&path, "alpha", "gamma").unwrap();
        let names = xlsx_defined_names(&path).unwrap();
        assert!(names.iter().any(|item| item.name == "gamma"));
        assert!(!names.iter().any(|item| item.name == "alpha"));
        assert!(xlsx_rename_defined_name(&path, "gamma", "beta").is_err());
        assert!(xlsx_rename_defined_name(&path, "missing", "delta").is_err());
        assert!(xlsx_rename_defined_name(&path, "beta", "  ").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn defined_names_can_be_removed() {
        let dir = temp_path("defined name remove");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("names.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_defined_name(&path, "alpha", "one!$A$1", None).unwrap();
        xlsx_set_defined_name(&path, "beta", "one!$B$1", None).unwrap();
        assert_eq!(xlsx_defined_names(&path).unwrap().len(), 2);
        xlsx_remove_defined_name(&path, "alpha").unwrap();
        let names = xlsx_defined_names(&path).unwrap();
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].name, "beta");
        xlsx_remove_defined_name(&path, "beta").unwrap();
        assert!(xlsx_defined_names(&path).unwrap().is_empty());
        assert!(xlsx_remove_defined_name(&path, "alpha").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn comments_can_be_removed() {
        let dir = temp_path("comment remove");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("comments.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_comments(
            &path,
            &[
                CellComment {
                    sheet: "one".to_string(),
                    cell: "A1".to_string(),
                    author: Some("lead".to_string()),
                    text: "first".to_string(),
                },
                CellComment {
                    sheet: "one".to_string(),
                    cell: "A2".to_string(),
                    author: Some("lead".to_string()),
                    text: "second".to_string(),
                },
            ],
        )
        .unwrap();
        assert_eq!(xlsx_comments(&path, None).unwrap().len(), 2);
        xlsx_remove_comment(&path, "A1").unwrap();
        let left = xlsx_comments(&path, None).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].cell, "A2");
        xlsx_remove_comment(&path, "A2").unwrap();
        assert!(xlsx_comments(&path, None).unwrap().is_empty());
        assert!(xlsx_remove_comment(&path, "A1").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn col_breaks_can_be_set() {
        let dir = temp_path("col breaks");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("colbreaks.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_col_breaks(&path).unwrap().is_empty());
        xlsx_set_col_breaks(&path, &[5, 3, 5]).unwrap();
        assert_eq!(xlsx_col_breaks(&path).unwrap(), vec![3, 5]);
        xlsx_set_row_breaks(&path, &[10]).unwrap();
        assert_eq!(xlsx_col_breaks(&path).unwrap(), vec![3, 5]);
        assert_eq!(xlsx_row_breaks(&path).unwrap(), vec![10]);
        xlsx_set_col_breaks(&path, &[]).unwrap();
        assert!(xlsx_col_breaks(&path).unwrap().is_empty());
        assert!(xlsx_set_col_breaks(&path, &[0]).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn page_breaks_can_be_cleared() {
        let dir = temp_path("clear breaks");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clearbreaks.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_row_breaks(&path, &[10, 20]).unwrap();
        xlsx_set_col_breaks(&path, &[5]).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(xml.contains("<rowBreaks"), "{xml}");
        assert!(xml.contains("<colBreaks"), "{xml}");
        xlsx_clear_page_breaks(&path).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(!xml.contains("<rowBreaks"), "{xml}");
        assert!(!xml.contains("<colBreaks"), "{xml}");
        assert!(xlsx_row_breaks(&path).unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn row_breaks_can_be_set() {
        let dir = temp_path("row breaks");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("breaks.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_row_breaks(&path).unwrap().is_empty());
        xlsx_set_row_breaks(&path, &[20, 10, 20]).unwrap();
        assert_eq!(xlsx_row_breaks(&path).unwrap(), vec![10, 20]);
        xlsx_set_row_breaks(&path, &[]).unwrap();
        assert!(xlsx_row_breaks(&path).unwrap().is_empty());
        assert!(xlsx_set_row_breaks(&path, &[0]).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_protection_can_be_cleared() {
        let dir = temp_path("unprotect");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("protected.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_protection(&path, &sheets).unwrap();
        let map = xlsx_protection_map(&path).unwrap();
        assert!(map[0].protection.protected);
        xlsx_clear_sheet_protection(&path).unwrap();
        let map = xlsx_protection_map(&path).unwrap();
        assert!(!map[0].protection.protected);
        assert!(xlsx_clear_sheet_protection(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn data_validations_can_be_removed() {
        let dir = temp_path("dv remove");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dv.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><dataValidations count="1"><dataValidation sqref="A1:A3" type="list" allowBlank="1"><formula1>"a,b"</formula1></dataValidation></dataValidations></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        assert_eq!(xlsx_data_validations(&path, None).unwrap().len(), 1);
        xlsx_remove_data_validation(&path, "A1:A3").unwrap();
        assert!(xlsx_data_validations(&path, None).unwrap().is_empty());
        assert!(xlsx_remove_data_validation(&path, "A1:A3").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn hyperlinks_can_be_removed() {
        let dir = temp_path("hyperlink remove");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("links.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_hyperlinks(
            &path,
            &[
                CellHyperlink {
                    cell: "A1".to_string(),
                    target: "https://example.com".to_string(),
                    display: None,
                    internal: false,
                },
                CellHyperlink {
                    cell: "A2".to_string(),
                    target: "https://example.org".to_string(),
                    display: None,
                    internal: false,
                },
            ],
        )
        .unwrap();
        assert_eq!(xlsx_hyperlinks(&path, None).unwrap().len(), 2);
        xlsx_remove_hyperlink(&path, "A1").unwrap();
        let links = xlsx_hyperlinks(&path, None).unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].cell, "A2");
        xlsx_remove_hyperlink(&path, "A2").unwrap();
        assert!(xlsx_hyperlinks(&path, None).unwrap().is_empty());
        assert!(xlsx_remove_hyperlink(&path, "A1").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn print_area_can_be_cleared() {
        let dir = temp_path("print area clear");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("print.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_print_layout(&path, None).unwrap().print_area.is_none());
        xlsx_set_print_area(&path, "A1:B4").unwrap();
        assert_eq!(
            xlsx_print_layout(&path, None)
                .unwrap()
                .print_area
                .as_deref(),
            Some("one!A1:B4")
        );
        xlsx_clear_print_area(&path).unwrap();
        assert!(xlsx_print_layout(&path, None).unwrap().print_area.is_none());
        assert!(xlsx_clear_print_area(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn header_footer_can_be_cleared() {
        let dir = temp_path("hf clear");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hf.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_header_footer(
            &path,
            &HeaderFooterInfo {
                odd_header: Some("&Cpage".to_string()),
                odd_footer: Some("&Cfooter".to_string()),
                even_header: None,
                even_footer: None,
                first_header: None,
                first_footer: None,
            },
        )
        .unwrap();
        let info = xlsx_header_footer(&path, None).unwrap();
        assert_eq!(info.odd_header.as_deref(), Some("&Cpage"));
        xlsx_clear_header_footer(&path).unwrap();
        let info = xlsx_header_footer(&path, None).unwrap();
        assert!(info.odd_header.is_none() && info.odd_footer.is_none());
        assert!(xlsx_clear_header_footer(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn core_properties_can_be_cleared() {
        let dir = temp_path("core clear");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("core.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let info = CoreProperties {
            title: Some("Title".to_string()),
            creator: Some("Author".to_string()),
            created: None,
            modified: None,
        };
        xlsx_set_core_properties(&path, &info).unwrap();
        let read = xlsx_core_properties(&path).unwrap();
        assert_eq!(read.title.as_deref(), Some("Title"));
        xlsx_clear_core_properties(&path).unwrap();
        let read = xlsx_core_properties(&path).unwrap();
        assert!(read.title.is_none() && read.creator.is_none());
        xlsx_clear_core_properties(&path).unwrap();
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn column_can_be_inserted() {
        let dir = temp_path("insert column");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("insert.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_insert_column(&path, 2).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let xml = read_entry(&mut archive, "xl/worksheets/sheet1.xml").unwrap();
        assert!(xml.contains(r#"<c r="C1""#), "{xml}");
        assert!(xml.contains(r#"<c r="C2""#), "{xml}");
        assert!(!xml.contains(r#"<c r="B1""#), "{xml}");
        assert!(xml.contains(r#"<c r="A1""#), "{xml}");
        assert!(xlsx_insert_column(&path, 0).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn empty_sheet_can_be_added() {
        let dir = temp_path("add sheet");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("add.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_add_empty_sheet(&path, "Extra").unwrap();
        let visibility = xlsx_sheet_visibility(&path).unwrap();
        assert_eq!(visibility.len(), 2);
        assert!(visibility.iter().any(|sheet| sheet.name == "Extra"));
        assert!(xlsx_add_empty_sheet(&path, "extra").is_err());
        assert!(xlsx_add_empty_sheet(&path, "bad/name").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn custom_properties_can_be_set() {
        let dir = temp_path("custom props");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("custom.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_custom_properties(&path).unwrap().is_empty());
        xlsx_set_custom_property(&path, "Department", "R&D").unwrap();
        let properties = xlsx_custom_properties(&path).unwrap();
        assert!(properties
            .iter()
            .any(|(key, value)| key == "Department" && value == "R&D"));
        xlsx_set_custom_property(&path, "department", "Sales").unwrap();
        let properties = xlsx_custom_properties(&path).unwrap();
        assert_eq!(
            properties
                .iter()
                .filter(|(key, _)| key.eq_ignore_ascii_case("department"))
                .count(),
            1
        );
        assert!(properties.iter().any(|(_, value)| value == "Sales"));
        assert!(xlsx_set_custom_property(&path, " ", "x").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rows_can_be_hidden() {
        let dir = temp_path("hidden rows");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hidden.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()], vec!["2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_hidden_rows(&path, &[2, 3]).unwrap();
        let layout = xlsx_hidden_layout(&path, None).unwrap();
        assert_eq!(layout.rows, vec![2, 3]);
        assert!(xlsx_set_hidden_rows(&path, &[0]).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn row_heights_can_be_set() {
        let dir = temp_path("row heights");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("heights.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        xlsx_set_row_heights(&path, &[(2, 30.0), (3, 25.5)]).unwrap();
        let heights = xlsx_row_heights(&path, None).unwrap();
        assert!(heights
            .iter()
            .any(|entry| entry.row == 2 && (entry.height - 30.0).abs() < 0.01));
        assert!(heights
            .iter()
            .any(|entry| entry.row == 3 && (entry.height - 25.5).abs() < 0.01));
        assert!(xlsx_set_row_heights(&path, &[(0, 20.0)]).is_err());
        assert!(xlsx_set_row_heights(&path, &[(2, 500.0)]).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_top_left_cell_can_be_set() {
        let dir = temp_path("topleft");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("topleft.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_sheet_top_left_cell(&path).unwrap().is_none());
        xlsx_set_sheet_top_left_cell(&path, "B20").unwrap();
        assert_eq!(
            xlsx_sheet_top_left_cell(&path).unwrap().as_deref(),
            Some("B20")
        );
        assert!(xlsx_set_sheet_top_left_cell(&path, "20").is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_right_to_left_can_be_set() {
        let dir = temp_path("rtl");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rtl.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(!xlsx_sheet_right_to_left(&path).unwrap());
        xlsx_set_sheet_right_to_left(&path, true).unwrap();
        assert!(xlsx_sheet_right_to_left(&path).unwrap());
        assert_eq!(xlsx_sheet_zoom(&path).unwrap(), 100);
        xlsx_set_sheet_right_to_left(&path, false).unwrap();
        assert!(!xlsx_sheet_right_to_left(&path).unwrap());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_gridlines_can_be_hidden() {
        let dir = temp_path("gridlines");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("grid.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert!(xlsx_sheet_gridlines(&path).unwrap());
        xlsx_set_sheet_gridlines(&path, false).unwrap();
        assert!(!xlsx_sheet_gridlines(&path).unwrap());
        xlsx_set_sheet_gridlines(&path, true).unwrap();
        assert!(xlsx_sheet_gridlines(&path).unwrap());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_zoom_can_be_set() {
        let dir = temp_path("zoom");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("zoom.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert_eq!(xlsx_sheet_zoom(&path).unwrap(), 100);
        xlsx_set_sheet_zoom(&path, 150).unwrap();
        assert_eq!(xlsx_sheet_zoom(&path).unwrap(), 150);
        xlsx_set_sheet_zoom(&path, 10).unwrap();
        assert_eq!(xlsx_sheet_zoom(&path).unwrap(), 10);
        assert!(xlsx_set_sheet_zoom(&path, 999).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn auto_filter_can_be_cleared() {
        let dir = temp_path("filter clear");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("filter.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        assert_eq!(
            xlsx_sheet_view(&path, None).unwrap().auto_filter.as_deref(),
            Some("A1:B2")
        );
        xlsx_clear_auto_filter(&path).unwrap();
        assert!(xlsx_sheet_view(&path, None).unwrap().auto_filter.is_none());
        assert!(xlsx_clear_auto_filter(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn frozen_panes_can_be_cleared() {
        let dir = temp_path("freeze clear");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("freeze.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane xSplit="1" ySplit="1" topLeftCell="B2" activePane="bottomRight" state="frozen"/><selection pane="bottomRight"/></sheetView></sheetViews><sheetData/></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let view = xlsx_sheet_view(&path, None).unwrap();
        assert_eq!((view.frozen_rows, view.frozen_columns), (1, 1));
        xlsx_clear_freeze_panes(&path).unwrap();
        let view = xlsx_sheet_view(&path, None).unwrap();
        assert_eq!((view.frozen_rows, view.frozen_columns), (0, 0));
        assert!(xlsx_clear_freeze_panes(&path).is_err());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn pivot_tables_are_read_back() {
        let dir = temp_path("pivots");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pivots.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><pivotTableParts count="1"><pivotTablePart r:id="rId3"/></pivotTableParts></worksheet>"#,
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable" Target="../pivotTables/pivotTable1.xml"/></Relationships>"#,
            ),
            (
                "xl/pivotTables/pivotTable1.xml",
                r#"<?xml version="1.0"?><pivotTableDefinition xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" name="PivotTable1" cacheId="1"><location ref="A1:C5" firstHeaderRow="1"/></pivotTableDefinition>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let pivots = xlsx_pivot_tables(&path, None).unwrap();
        assert_eq!(pivots.len(), 1);
        assert_eq!(pivots[0].name, "PivotTable1");
        assert_eq!(pivots[0].cache_id, 1);
        assert_eq!(pivots[0].range, "A1:C5");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn tables_are_read_back() {
        let dir = temp_path("tables");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tables.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><tableParts count="1"><tablePart r:id="rId2"/></tableParts></worksheet>"#,
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/table" Target="../tables/table1.xml"/></Relationships>"#,
            ),
            (
                "xl/tables/table1.xml",
                r#"<?xml version="1.0"?><table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="1" name="Table1" displayName="Table1" ref="A1:B3" totalsRowShown="0"><tableColumns count="2"><tableColumn id="1" name="Name"/><tableColumn id="2" name="Qty"/></tableColumns></table>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let tables = xlsx_tables(&path, None).unwrap();
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].name, "Table1");
        assert_eq!(tables[0].range, "A1:B3");
        assert_eq!(tables[0].columns, vec!["Name", "Qty"]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn images_are_read_back() {
        let dir = temp_path("images");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("images.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><drawing r:id="rId2"/></worksheet>"#,
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing" Target="../drawings/drawing1.xml"/></Relationships>"#,
            ),
            (
                "xl/drawings/drawing1.xml",
                r#"<?xml version="1.0"?><xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><xdr:twoCellAnchor><xdr:from><xdr:col>1</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>2</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>3</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>6</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to><xdr:pic><xdr:nvPicPr><xdr:cNvPr id="2" name="Logo"/><xdr:cNvPicPr/></xdr:nvPicPr><xdr:blipFill><a:blip r:embed="rId1"/></xdr:blipFill><xdr:spPr/></xdr:pic><xdr:clientData/></xdr:twoCellAnchor></xdr:wsDr>"#,
            ),
            (
                "xl/drawings/_rels/drawing1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image1.png"/></Relationships>"#,
            ),
            ("xl/media/image1.png", "not-a-real-png"),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let images = xlsx_images(&path, None).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].name.as_deref(), Some("Logo"));
        assert_eq!(images[0].anchor.as_deref(), Some("B3"));
        assert_eq!(images[0].media, "xl/media/image1.png");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn charts_are_read_back() {
        let dir = temp_path("charts");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chart.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><drawing r:id="rId2"/></worksheet>"#,
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing" Target="../drawings/drawing1.xml"/></Relationships>"#,
            ),
            (
                "xl/drawings/drawing1.xml",
                r#"<?xml version="1.0"?><xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><xdr:graphicFrame><c:chart r:id="rId1"/></xdr:graphicFrame></xdr:wsDr>"#,
            ),
            (
                "xl/drawings/_rels/drawing1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="../charts/chart1.xml"/></Relationships>"#,
            ),
            (
                "xl/charts/chart1.xml",
                r#"<?xml version="1.0"?><c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx></c:title><c:barChart><c:ser><c:tx><c:strRef><c:f>one!$B$1</c:f></c:strRef></c:tx></c:ser><c:ser><c:tx><c:strRef><c:f>one!$C$1</c:f></c:strRef></c:tx></c:ser></c:barChart></c:chart></c:chartSpace>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let charts = xlsx_charts(&path, None).unwrap();
        assert_eq!(charts.len(), 1);
        assert_eq!(charts[0].kind, "bar");
        assert_eq!(charts[0].title.as_deref(), Some("Sales"));
        assert_eq!(charts[0].series.len(), 2);
        assert_eq!(charts[0].series[0], "one!$B$1");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_dimension_is_read_back() {
        let dir = temp_path("dimension");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dim.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:C9"/><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let dim = xlsx_sheet_dimension(&path, None).unwrap();
        assert_eq!(dim.range, "A1:C9");
        assert_eq!(dim.rows, 9);
        assert_eq!(dim.cols, 3);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_dimension_is_derived_without_tag() {
        let dir = temp_path("dimension derived");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dim2.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="3"><c r="B3"><v>2</v></c></row></sheetData></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let dim = xlsx_sheet_dimension(&path, None).unwrap();
        assert_eq!(dim.range, "A1:B3");
        assert_eq!(dim.rows, 3);
        assert_eq!(dim.cols, 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn defined_names_are_read_back() {
        let dir = temp_path("defined names");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("names.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets><definedNames><definedName name="Data">one!$A$1:$C$9</definedName><definedName name="_xlnm.Print_Area" localSheetId="0">one!$A$1:$B$2</definedName><definedName name="Hidden" hidden="1">one!$Z$1</definedName></definedNames></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let names = xlsx_defined_names(&path).unwrap();
        assert_eq!(names.len(), 3);
        assert_eq!(names[0].name, "Data");
        assert_eq!(names[0].value, "one!$A$1:$C$9");
        assert_eq!(names[0].scope, None);
        assert_eq!(names[1].scope.as_deref(), Some("one"));
        assert!(!names[1].hidden);
        assert!(names[2].hidden);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_hyperlinks_are_read_back() {
        let dir = temp_path("hyperlinks");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("links.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><hyperlinks><hyperlink ref="A1" r:id="rId2" display="site"/><hyperlink ref="B2" location="one!A1" display="back"/></hyperlinks></worksheet>"#,
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.com" TargetMode="External"/></Relationships>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let links = xlsx_hyperlinks(&path, None).unwrap();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].cell, "A1");
        assert_eq!(links[0].target, "https://example.com");
        assert!(!links[0].internal);
        assert_eq!(links[0].display.as_deref(), Some("site"));
        assert_eq!(links[1].cell, "B2");
        assert_eq!(links[1].target, "one!A1");
        assert!(links[1].internal);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn cell_comments_are_read_back() {
        let dir = temp_path("comments");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("comments.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><legacyDrawing r:id="rIdV"/></worksheet>"#,
            ),
            (
                "xl/worksheets/_rels/sheet1.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdC" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="../comments1.xml"/></Relationships>"#,
            ),
            (
                "xl/comments1.xml",
                r#"<?xml version="1.0"?><comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><authors><author>Alice</author><author>Bob</author></authors><commentList><comment ref="A1" authorId="0"><text><r><t>hello </t></r><r><t>world</t></r></text></comment><comment ref="B2" authorId="1"><text><t>second</t></text></comment></commentList></comments>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let comments = xlsx_comments(&path, None).unwrap();
        assert_eq!(comments.len(), 2);
        assert_eq!(comments[0].cell, "A1");
        assert_eq!(comments[0].author.as_deref(), Some("Alice"));
        assert_eq!(comments[0].text, "hello world");
        assert_eq!(comments[1].author.as_deref(), Some("Bob"));
        assert_eq!(comments[1].text, "second");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_tab_colors_are_read_back() {
        let dir = temp_path("tab colors");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tabs.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/><sheet name="two" sheetId="2" r:id="rId2"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetPr><tabColor rgb="FFFF0000"/></sheetPr><sheetData/></worksheet>"#,
            ),
            (
                "xl/worksheets/sheet2.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let colors = xlsx_sheet_tab_colors(&path).unwrap();
        assert_eq!(colors.len(), 2);
        assert_eq!(colors[0].sheet, "one");
        assert_eq!(colors[0].color.as_deref(), Some("FFFF0000"));
        assert_eq!(colors[1].sheet, "two");
        assert_eq!(colors[1].color, None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn outline_groups_are_read_back() {
        let dir = temp_path("outline");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("outline.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="2" outlineLevel="1" hidden="1" collapsed="1"><c r="A2"><v>2</v></c></row></sheetData><cols><col min="2" max="3" outlineLevel="1" hidden="1"/><col min="4" max="4" outlineLevel="2"/></cols></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let outline = xlsx_outline(&path, None).unwrap();
        assert_eq!(outline.rows.len(), 1);
        assert_eq!(outline.rows[0].index, "2");
        assert_eq!(outline.rows[0].level, 1);
        assert!(outline.rows[0].hidden);
        assert!(outline.rows[0].collapsed);
        assert_eq!(outline.cols.len(), 2);
        assert_eq!(outline.cols[0].index, "2:3");
        assert_eq!(outline.cols[1].index, "4");
        assert_eq!(outline.cols[1].level, 2);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn header_footer_texts_are_read_back() {
        let dir = temp_path("header footer");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hf.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><headerFooter differentOddEven="1"><oddHeader>&amp;C page &amp;P</oddHeader><oddFooter>&amp;L date</oddFooter><evenHeader>even</evenHeader></headerFooter></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let info = xlsx_header_footer(&path, None).unwrap();
        assert_eq!(info.odd_header.as_deref(), Some("&C page &P"));
        assert_eq!(info.odd_footer.as_deref(), Some("&L date"));
        assert_eq!(info.even_header.as_deref(), Some("even"));
        assert_eq!(info.first_header, None);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn page_setup_is_read_back() {
        let dir = temp_path("page setup");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("setup.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><pageSetup orientation="landscape" paperSize="9" fitToWidth="1" fitToHeight="2" scale="80"/></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let setup = xlsx_page_setup(&path, None).unwrap();
        assert_eq!(setup.orientation.as_deref(), Some("landscape"));
        assert_eq!(setup.paper_size, Some(9));
        assert_eq!(setup.fit_to_width, Some(1));
        assert_eq!(setup.fit_to_height, Some(2));
        assert_eq!(setup.scale, Some(80));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn merged_ranges_are_read_back() {
        let dir = temp_path("merged readback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("merged.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>title</t></is></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let ranges = xlsx_merged_ranges(&path, None).unwrap();
        assert_eq!(ranges, vec!["A1:B1".to_string()]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn header_names_read_first_row_cells() {
        let dir = temp_path("header names");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("headers.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into(), "amount".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        write_sheets_with_formats(&path, &sheets, &[Vec::new()]).unwrap();
        let names = xlsx_header_names(&path, None).unwrap();
        assert_eq!(
            names,
            vec![
                ("A".to_string(), "id".to_string()),
                ("B".to_string(), "amount".to_string())
            ]
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_view_reads_frozen_panes_and_auto_filter() {
        let dir = temp_path("sheet view");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("view.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into(), "amount".into()],
            rows: vec![vec!["1".into(), "2".into()]],
        }];
        write_sheets_with_formats_widths_and_protection(
            &path,
            &sheets,
            &[Vec::new()],
            &[Vec::new()],
            true,
            true,
            false,
            None,
            true,
            true,
            &[],
            &[],
        )
        .unwrap();
        let view = xlsx_sheet_view(&path, None).unwrap();
        assert_eq!(view.frozen_rows, 1);
        assert_eq!(view.frozen_columns, 0);
        assert_eq!(view.auto_filter.as_deref(), Some("A1:B2"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn conditional_formats_are_read_back_with_colors() {
        let dir = temp_path("cf readback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cf.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into(), "amount".into()],
            rows: vec![vec!["1".into(), "1200".into()]],
        }];
        let rules = vec![ConditionalRule {
            column: "amount".to_string(),
            operator: ">".to_string(),
            value: "1000".to_string(),
            color: "red".to_string(),
        }];
        write_sheets_with_formats_widths_and_protection(
            &path,
            &sheets,
            &[Vec::new()],
            &[Vec::new()],
            true,
            true,
            false,
            None,
            true,
            true,
            &rules,
            &[],
        )
        .unwrap();
        let formats = xlsx_conditional_formats(&path, None).unwrap();
        assert_eq!(formats.len(), 1, "{formats:?}");
        assert_eq!(formats[0].range, "B2:B2");
        assert_eq!(formats[0].rule_type, "cellIs");
        assert_eq!(formats[0].operator.as_deref(), Some("greaterThan"));
        assert_eq!(formats[0].value.as_deref(), Some("1000"));
        assert_eq!(formats[0].color.as_deref(), Some("FFFFC7CE"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn formulas_are_read_back_with_cached_values() {
        let dir = temp_path("formula readback");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("formulas.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        use std::io::Write as _;
        for (name, body) in [
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>SUM(B2:C2)</f><v>3</v></c></row></sheetData></worksheet>"#,
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let formulas = xlsx_formulas(&path, None).unwrap();
        assert_eq!(
            formulas,
            vec![FormulaCell {
                cell: "A1".to_string(),
                formula: "SUM(B2:C2)".to_string(),
                cached_value: Some("3".to_string()),
            }]
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn protection_map_rejects_workbooks_without_sheets() {
        let dir = temp_path("protection map empty");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("empty.xlsx");
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("xl/workbook.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        use std::io::Write as _;
        zip.write_all(
            br#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets></sheets></workbook>"#,
        )
        .unwrap();
        zip.finish().unwrap();
        let error = xlsx_protection_map(&path).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains("no worksheets"), "{error}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn protection_map_rejects_non_xlsx_files() {
        let dir = temp_path("protection map invalid");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("not-a-workbook.xlsx");
        std::fs::write(&path, "id,amount\n1,10\n").unwrap();
        let error = xlsx_protection_map(&path).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains("not a zip/xlsx"), "{error}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn protection_map_matches_single_sheet_reads() {
        let dir = temp_path("protection map matches");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_options_and_password(
            &path,
            &sheets,
            &[],
            true,
            true,
            Some("test"),
            true,
            false,
        )
        .unwrap();
        let map = xlsx_protection_map(&path).unwrap();
        for entry in &map {
            let single = xlsx_sheet_protection(&path, Some(&entry.name)).unwrap();
            assert_eq!(entry.protection, single, "{}", entry.name);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn protection_map_reports_granularity() {
        let dir = temp_path("protection map granularity");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_options_and_password(
            &path,
            &sheets,
            &[],
            true,
            true,
            Some("test"),
            false,
            true,
        )
        .unwrap();
        let map = xlsx_protection_map(&path).unwrap();
        assert_eq!(map.len(), 2);
        for entry in &map {
            assert!(entry.protection.protected);
            assert!(!entry.protection.objects_locked);
            assert!(entry.protection.scenarios_locked);
            assert!(entry.protection.password_protected);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn protection_map_reports_every_sheet() {
        let dir = temp_path("protection map");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_protection_password(&path, &sheets, "test").unwrap();
        let map = xlsx_protection_map(&path).unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map[0].name, "one");
        assert_eq!(map[1].name, "two");
        for entry in &map {
            assert!(entry.protection.protected);
            assert!(entry.protection.objects_locked);
            assert!(entry.protection.scenarios_locked);
            assert!(entry.protection.password_protected);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn protection_password_and_granularity_round_trip() {
        let dir = temp_path("protection roundtrip");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.xlsx");
        let sheets = vec![Sheet {
            name: "one".to_string(),
            headers: vec!["id".into()],
            rows: vec![vec!["1".into()]],
        }];
        write_sheets_with_options_and_password(
            &path,
            &sheets,
            &[],
            true,
            true,
            Some("test"),
            true,
            false,
        )
        .unwrap();
        let detail = xlsx_sheet_protection(&path, None).unwrap();
        assert!(detail.protected);
        assert!(detail.objects_locked);
        assert!(!detail.scenarios_locked);
        assert!(detail.password_protected);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_protection_can_use_a_password() {
        let dir = temp_path("multi pass");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_protection_password(&path, &sheets, "test").unwrap();
        for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
            let xml = read_zip(&path, name);
            assert!(xml.contains("password=\"CBEB\""), "{name}: {xml}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_formats_widths_and_protection_coexist() {
        use crate::layout::NumberFormat;
        let dir = temp_path("multi fmt widths protect");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into(), "amount".into()],
                rows: vec![vec!["1".into(), "1234.5".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["rate".into()],
                rows: vec![vec!["0.125".into()]],
            },
        ];
        let formats = vec![
            vec![NumberFormat::Plain, NumberFormat::parse("0.00").unwrap()],
            vec![NumberFormat::parse("0.0%").unwrap()],
        ];
        let widths = vec![
            vec![("amount".to_string(), 20.0)],
            vec![("rate".to_string(), 25.0)],
        ];
        write_sheets_with_formats_widths_and_options(
            &path, &sheets, &formats, &widths, true, true, true,
        )
        .unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"0.00\""), "{styles}");
        assert!(styles.contains("formatCode=\"0.0%\""), "{styles}");
        for (name, width) in [
            ("xl/worksheets/sheet1.xml", "20"),
            ("xl/worksheets/sheet2.xml", "25"),
        ] {
            let xml = read_zip(&path, name);
            assert!(xml.contains(&format!("width=\"{width}\"")), "{name}: {xml}");
            assert!(
                xml.contains("<sheetProtection sheet=\"1\" objects=\"1\" scenarios=\"1\"/>"),
                "{name}: {xml}"
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_protection_is_written_on_every_sheet() {
        let dir = temp_path("multi protect");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["id".into()],
                rows: vec![vec!["2".into()]],
            },
        ];
        write_sheets_with_protection(&path, &sheets).unwrap();
        for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
            let xml = read_zip(&path, name);
            assert!(
                xml.contains("<sheetProtection sheet=\"1\" objects=\"1\" scenarios=\"1\"/>"),
                "{name}: {xml}"
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_formats_widths_and_no_freeze_coexist() {
        use crate::layout::NumberFormat;
        let dir = temp_path("multiallnofreeze");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into(), "amount".into()],
                rows: vec![vec!["1".into(), "1234.5".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["rate".into()],
                rows: vec![vec!["0.125".into()]],
            },
        ];
        let formats = vec![
            vec![NumberFormat::Plain, NumberFormat::parse("0.00").unwrap()],
            vec![NumberFormat::parse("0.0%").unwrap()],
        ];
        let widths = vec![
            vec![("amount".to_string(), 20.0)],
            vec![("rate".to_string(), 25.0)],
        ];
        write_sheets_with_formats_widths_and_options(
            &path, &sheets, &formats, &widths, false, true, false,
        )
        .unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"0.00\""), "{styles}");
        assert!(styles.contains("formatCode=\"0.0%\""), "{styles}");
        let one = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(one.contains("width=\"20\""), "{one}");
        assert!(!one.contains("<pane "), "{one}");
        let two = read_zip(&path, "xl/worksheets/sheet2.xml");
        assert!(two.contains("width=\"25\""), "{two}");
        assert!(!two.contains("<pane "), "{two}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_formats_survive_without_freeze() {
        use crate::layout::NumberFormat;
        let dir = temp_path("multifmtsnofreeze");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into(), "amount".into()],
                rows: vec![vec!["1".into(), "1234.5".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["rate".into()],
                rows: vec![vec!["0.125".into()]],
            },
        ];
        let formats = vec![
            vec![NumberFormat::Plain, NumberFormat::parse("0.00").unwrap()],
            vec![NumberFormat::parse("0.0%").unwrap()],
        ];
        write_sheets_with_formats_and_options(&path, &sheets, &formats, false, true).unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"0.00\""), "{styles}");
        assert!(styles.contains("formatCode=\"0.0%\""), "{styles}");
        let one = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(!one.contains("<pane "), "{one}");
        let two = read_zip(&path, "xl/worksheets/sheet2.xml");
        assert!(!two.contains("<pane "), "{two}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_formats_and_widths_coexist() {
        use crate::layout::NumberFormat;
        let dir = temp_path("multifmtswidths");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into(), "amount".into()],
                rows: vec![vec!["1".into(), "1234.5".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["rate".into()],
                rows: vec![vec!["0.125".into()]],
            },
        ];
        let formats = vec![
            vec![
                NumberFormat::Plain,
                NumberFormat::parse("[Red]#,##0.00").unwrap(),
            ],
            vec![NumberFormat::parse("0.0%").unwrap()],
        ];
        let widths = vec![
            vec![("amount".to_string(), 20.0)],
            vec![("rate".to_string(), 25.0)],
        ];
        write_sheets_with_formats_and_widths(&path, &sheets, &formats, &widths).unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"[Red]#,##0.00\""), "{styles}");
        assert!(styles.contains("formatCode=\"0.0%\""), "{styles}");
        let one = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(one.contains("width=\"20\""), "{one}");
        let two = read_zip(&path, "xl/worksheets/sheet2.xml");
        assert!(two.contains("width=\"25\""), "{two}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_sheet_widths_apply_per_sheet() {
        let dir = temp_path("multiwidths");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("multi.xlsx");
        let sheets = vec![
            Sheet {
                name: "one".to_string(),
                headers: vec!["id".into(), "amount".into()],
                rows: vec![vec!["1".into(), "10".into()]],
            },
            Sheet {
                name: "two".to_string(),
                headers: vec!["rate".into()],
                rows: vec![vec!["0.25".into()]],
            },
        ];
        let widths = vec![
            vec![("amount".to_string(), 18.0)],
            vec![("rate".to_string(), 25.0)],
        ];
        write_sheets_with_widths(&path, &sheets, &widths).unwrap();
        let one = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert!(one.contains("width=\"18\""), "{one}");
        let two = read_zip(&path, "xl/worksheets/sheet2.xml");
        assert!(two.contains("width=\"25\""), "{two}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn protection_state_is_read_back() {
        let dir = temp_path("readprotection");
        std::fs::create_dir_all(&dir).unwrap();
        let intact = dir.join("intact.csv");
        let protected = dir.join("protected.xlsx");
        let plain = dir.join("plain.xlsx");
        std::fs::write(&intact, "id,amount\n1,10\n").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_protection(&intact, &protected, Delimiter::Comma, &tx).unwrap();
        write_sheets(
            &plain,
            &[Sheet {
                name: "plain".into(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            }],
        )
        .unwrap();
        assert!(xlsx_sheet_is_protected(&protected, None).unwrap());
        assert!(!xlsx_sheet_is_protected(&plain, None).unwrap());
        let default = xlsx_sheet_protection(&protected, None).unwrap();
        assert!(default.protected);
        assert!(default.objects_locked);
        assert!(default.scenarios_locked);
        assert!(!default.password_protected);

        let opts = dir.join("opts.xlsx");
        write_sheets_with_options_and_password(
            &opts,
            &[Sheet {
                name: "opts".into(),
                headers: vec!["id".into()],
                rows: vec![vec!["1".into()]],
            }],
            &[],
            true,
            true,
            Some("test"),
            false,
            true,
        )
        .unwrap();
        let detail = xlsx_sheet_protection(&opts, None).unwrap();
        assert!(detail.protected);
        assert!(!detail.objects_locked);
        assert!(detail.scenarios_locked);
        assert!(detail.password_protected);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn same_colour_rules_share_one_dxf() {
        let dir = temp_path("dxfreuse");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("rules.csv");
        let output = dir.join("rules.xlsx");
        std::fs::write(&input, "id,amount\n1,500\n2,1500\n").unwrap();
        let rules = vec![
            ConditionalRule {
                column: "id".to_string(),
                operator: ">".to_string(),
                value: "0".to_string(),
                color: "red".to_string(),
            },
            ConditionalRule {
                column: "amount".to_string(),
                operator: ">".to_string(),
                value: "1000".to_string(),
                color: "red".to_string(),
            },
        ];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"1\">"), "{styles}");
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert_eq!(sheet.matches("dxfId=\"0\"").count(), 2, "{sheet}");
        assert!(!sheet.contains("dxfId=\"1\""), "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn blue_rules_share_one_dxf() {
        let dir = temp_path("dxfblue");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("rules.csv");
        let output = dir.join("rules.xlsx");
        std::fs::write(&input, "id,amount\n1,500\n2,1500\n").unwrap();
        let rules = vec![
            ConditionalRule {
                column: "id".to_string(),
                operator: ">".to_string(),
                value: "0".to_string(),
                color: "blue".to_string(),
            },
            ConditionalRule {
                column: "amount".to_string(),
                operator: ">".to_string(),
                value: "1000".to_string(),
                color: "blue".to_string(),
            },
        ];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"1\">"), "{styles}");
        assert!(styles.contains("FFBDD7EE"), "{styles}");
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert_eq!(sheet.matches("dxfId=\"0\"").count(), 2, "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn three_colours_create_three_dxfs() {
        let dir = temp_path("dxfthree");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("rules.csv");
        let output = dir.join("rules.xlsx");
        std::fs::write(&input, "id,amount,status\n1,500,ok\n2,1500,bad\n").unwrap();
        let rules = vec![
            ConditionalRule {
                column: "id".to_string(),
                operator: ">".to_string(),
                value: "0".to_string(),
                color: "red".to_string(),
            },
            ConditionalRule {
                column: "amount".to_string(),
                operator: ">".to_string(),
                value: "1000".to_string(),
                color: "blue".to_string(),
            },
            ConditionalRule {
                column: "status".to_string(),
                operator: "=".to_string(),
                value: "bad".to_string(),
                color: "green".to_string(),
            },
        ];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"3\">"), "{styles}");
        assert!(styles.contains("FFFFC7CE"), "{styles}");
        assert!(styles.contains("FFBDD7EE"), "{styles}");
        assert!(styles.contains("FFC6EFCE"), "{styles}");
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        for id in ["0", "1", "2"] {
            assert_eq!(
                sheet.matches(&format!("dxfId=\"{id}\"")).count(),
                1,
                "dxf {id}: {sheet}"
            );
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn unknown_rule_colours_fall_back_to_red() {
        let dir = temp_path("dxfunknown");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("rules.csv");
        let output = dir.join("rules.xlsx");
        std::fs::write(&input, "id,amount\n1,500\n2,1500\n").unwrap();
        let rules = vec![ConditionalRule {
            column: "amount".to_string(),
            operator: ">".to_string(),
            value: "1000".to_string(),
            color: "purple".to_string(),
        }];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"1\">"), "{styles}");
        assert!(styles.contains("FFFFC7CE"), "{styles}");
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert_eq!(sheet.matches("dxfId=\"0\"").count(), 1, "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn amber_rules_use_the_yellow_dxf() {
        let dir = temp_path("dxfamber");
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("rules.csv");
        let output = dir.join("rules.xlsx");
        std::fs::write(&input, "id,amount\n1,500\n2,1500\n").unwrap();
        let rules = vec![ConditionalRule {
            column: "amount".to_string(),
            operator: ">".to_string(),
            value: "1000".to_string(),
            color: "amber".to_string(),
        }];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"1\">"), "{styles}");
        assert!(styles.contains("FFFFEB9C"), "{styles}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn dxf_colour_table_maps_every_alias() {
        let dir = temp_path("dxftable");
        std::fs::create_dir_all(&dir).unwrap();
        for (color, argb) in [
            ("red", "FFFFC7CE"),
            ("blue", "FFBDD7EE"),
            ("green", "FFC6EFCE"),
            ("amber", "FFFFEB9C"),
            ("yellow", "FFFFEB9C"),
            ("purple", "FFFFC7CE"),
        ] {
            let input = dir.join(format!("{color}.csv"));
            let output = dir.join(format!("{color}.xlsx"));
            std::fs::write(&input, "id,amount\n1,1500\n").unwrap();
            let rules = vec![ConditionalRule {
                column: "amount".to_string(),
                operator: ">".to_string(),
                value: "1000".to_string(),
                color: color.to_string(),
            }];
            let (tx, _rx) = std::sync::mpsc::channel();
            csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
            let styles = read_zip(&output, "xl/styles.xml");
            assert!(styles.contains("<dxfs count=\"1\">"), "{color}: {styles}");
            assert!(styles.contains(argb), "{color}: {styles}");
            let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
            assert_eq!(sheet.matches("dxfId=\"0\"").count(), 1, "{color}: {sheet}");
        }
        let input = dir.join("alias.csv");
        let output = dir.join("alias.xlsx");
        std::fs::write(&input, "id,amount\n1,1500\n").unwrap();
        let rules = vec![
            ConditionalRule {
                column: "id".to_string(),
                operator: ">".to_string(),
                value: "0".to_string(),
                color: "amber".to_string(),
            },
            ConditionalRule {
                column: "amount".to_string(),
                operator: ">".to_string(),
                value: "1000".to_string(),
                color: "yellow".to_string(),
            },
        ];
        let (tx, _rx) = std::sync::mpsc::channel();
        csv_to_xlsx_with_rules(&input, &output, Delimiter::Comma, &tx, &rules).unwrap();
        let styles = read_zip(&output, "xl/styles.xml");
        assert!(styles.contains("<dxfs count=\"1\">"), "{styles}");
        let sheet = read_zip(&output, "xl/worksheets/sheet1.xml");
        assert_eq!(sheet.matches("dxfId=\"0\"").count(), 2, "{sheet}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sheet_password_hashes_match_excel() {
        assert_eq!(sheet_password_hash("test"), "CBEB");
        assert_eq!(sheet_password_hash("password"), "83AF");
        assert_eq!(sheet_password_hash(""), "CE4B");
    }

    #[test]
    fn formats_are_mapped_into_export_styles_and_round_trip() {
        use crate::layout::NumberFormat;
        let path = temp_path("formatted.xlsx");
        let output = temp_path("formatted.csv");
        let sheet = Sheet {
            name: "formatted".to_string(),
            headers: vec![
                "amount".into(),
                "rate".into(),
                "when".into(),
                "label".into(),
                "clock".into(),
                "code".into(),
                "frac".into(),
                "pctg".into(),
                "pct0".into(),
                "ampm".into(),
                "ampms".into(),
                "ampmh".into(),
                "shortdate".into(),
                "shortdt".into(),
                "shortdts".into(),
                "dashdate".into(),
                "dashdt".into(),
                "dashdts".into(),
                "shortampm".into(),
                "shortampms".into(),
                "dashampm".into(),
                "dashampms".into(),
                "isoampm".into(),
                "isoampms".into(),
                "daydate".into(),
                "padshort".into(),
            ],
            rows: vec![vec![
                "1234.5".into(),
                "0.123".into(),
                "2024-01-02".into(),
                "001".into(),
                "06:30:15".into(),
                "123".into(),
                "1.25".into(),
                "12345.6".into(),
                "12345.6".into(),
                "13:04:05".into(),
                "13:04:05".into(),
                "13:04:05".into(),
                "2024-01-02".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02 13:04:05".into(),
                "2024-01-02".into(),
                "2024-01-02".into(),
            ]],
        };
        write_sheets_with_formats(
            &path,
            &[sheet],
            &[vec![
                NumberFormat::parse("#,##0.00").unwrap(),
                NumberFormat::parse("0.0%").unwrap(),
                NumberFormat::parse("yyyy-mm-dd").unwrap(),
                NumberFormat::parse("@").unwrap(),
                NumberFormat::parse("hh:mm:ss").unwrap(),
                NumberFormat::parse("@").unwrap(),
                NumberFormat::parse("# ?/?").unwrap(),
                NumberFormat::parse("#,##0.0%").unwrap(),
                NumberFormat::parse("#,##0%").unwrap(),
                NumberFormat::parse("h:mm AM/PM").unwrap(),
                NumberFormat::parse("h:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("hh AM/PM").unwrap(),
                NumberFormat::parse("m/d/yy").unwrap(),
                NumberFormat::parse("m/d/yy h:mm").unwrap(),
                NumberFormat::parse("m/d/yy h:mm:ss").unwrap(),
                NumberFormat::parse("yy-mm-dd").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm:ss").unwrap(),
                NumberFormat::parse("m/d/yy h:mm AM/PM").unwrap(),
                NumberFormat::parse("m/d/yy h:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm AM/PM").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("yyyy-mm-dd hh:mm AM/PM").unwrap(),
                NumberFormat::parse("yyyy-mm-dd hh:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("d/m/yyyy").unwrap(),
                NumberFormat::parse("mm/dd/yy").unwrap(),
            ]],
        )
        .unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
        assert!(styles.contains("formatCode=\"0.0%\""), "{styles}");
        assert!(styles.contains("formatCode=\"yyyy-mm-dd\""), "{styles}");
        assert!(styles.contains("formatCode=\"hh:mm:ss\""), "{styles}");
        assert!(styles.contains("formatCode=\"@\""), "{styles}");
        assert!(styles.contains("formatCode=\"# ?/?\""), "{styles}");
        assert!(styles.contains("formatCode=\"#,##0.0%\""), "{styles}");
        assert!(styles.contains("formatCode=\"#,##0%\""), "{styles}");
        assert!(styles.contains("formatCode=\"h:mm AM/PM\""), "{styles}");
        assert!(styles.contains("formatCode=\"h:mm:ss AM/PM\""), "{styles}");
        assert!(styles.contains("formatCode=\"hh AM/PM\""), "{styles}");
        assert!(styles.contains("formatCode=\"m/d/yy\""), "{styles}");
        assert!(styles.contains("formatCode=\"m/d/yy h:mm\""), "{styles}");
        assert!(styles.contains("formatCode=\"m/d/yy h:mm:ss\""), "{styles}");
        assert!(styles.contains("formatCode=\"yy-mm-dd\""), "{styles}");
        assert!(styles.contains("formatCode=\"yy-mm-dd h:mm\""), "{styles}");
        assert!(
            styles.contains("formatCode=\"yy-mm-dd h:mm:ss\""),
            "{styles}"
        );
        read_xlsx_to_csv(&path, &output, None).unwrap();
        assert_eq!(
            std::fs::read_to_string(&output).unwrap(),
            "amount,rate,when,label,clock,code,frac,pctg,pct0,ampm,ampms,ampmh,shortdate,shortdt,shortdts,dashdate,dashdt,dashdts,shortampm,shortampms,dashampm,dashampms,isoampm,isoampms,daydate,padshort\n1234.5,0.123,2024-01-02,001,06:30:15,123,1.25,12345.6,12345.6,13:04:05,13:04:05,13:04:05,2024-01-02,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02T13:04:05,2024-01-02,2024-01-02\n"
        );
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(output);
    }

    #[test]
    fn builtin_date_num_fmt_14_reads_as_an_iso_date() {
        use crate::layout::NumberFormat;
        let styles = r#"<styleSheet><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#;
        let formats = style_number_formats(styles);
        assert_eq!(formats.len(), 2);
        assert_eq!(formats[0], None);
        assert_eq!(
            formats[1],
            Some(NumberFormat::DateTime {
                pattern: "yyyy-mm-dd".into()
            })
        );
    }

    #[test]
    fn elapsed_formats_export_as_serial_and_round_trip_raw() {
        use crate::layout::NumberFormat;
        let path = temp_path("elapsed.xlsx");
        let output = temp_path("elapsed.csv");
        let sheet = Sheet {
            name: "elapsed".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![vec!["1.5".into(), "36:00:00".into()]],
        };
        let format = NumberFormat::parse("[h]:mm:ss").unwrap();
        write_sheets_with_formats(&path, &[sheet], &[vec![format.clone(), format]]).unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert!(styles.contains("formatCode=\"[h]:mm:ss\""), "{styles}");
        let sheet_xml = read_zip(&path, "xl/worksheets/sheet1.xml");
        assert_eq!(sheet_xml.matches("<v>1.5</v>").count(), 2, "{sheet_xml}");
        read_xlsx_to_csv(&path, &output, None).unwrap();
        assert_eq!(std::fs::read_to_string(&output).unwrap(), "a,b\n1.5,1.5\n");
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(output);
    }

    #[test]
    fn repeated_column_formats_are_deduplicated_across_rows() {
        use crate::layout::NumberFormat;
        let path = temp_path("dedup-formats.xlsx");
        let sheet = Sheet {
            name: "dedup".to_string(),
            headers: vec!["a".into(), "b".into()],
            rows: vec![
                vec!["1.5".into(), "2.5".into()],
                vec!["3.5".into(), "4.5".into()],
            ],
        };
        let format = NumberFormat::parse("#,##0.00").unwrap();
        write_sheets_with_formats(&path, &[sheet], &[vec![format.clone(), format]]).unwrap();
        let styles = read_zip(&path, "xl/styles.xml");
        assert_eq!(
            styles.matches("formatCode=\"#,##0.00\"").count(),
            1,
            "{styles}"
        );
        let columns = xlsx_column_formats(&path, None).unwrap();
        assert_eq!(columns.len(), 2, "{columns:?}");
        assert_eq!(columns[0].0, "a");
        assert_eq!(columns[1].0, "b");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn custom_format_codes_survive_import_readback() {
        use crate::layout::NumberFormat;
        let path = temp_path("custom-format-import.xlsx");
        let sheet = Sheet {
            name: "custom".to_string(),
            headers: vec!["amount".into()],
            rows: vec![vec!["1234.5".into()]],
        };
        let custom = NumberFormat::parse_raw("[$-409]m/d/yyyy").unwrap();
        write_sheets_with_formats(&path, &[sheet], &[vec![custom.clone()]]).unwrap();
        let columns = xlsx_column_formats(&path, None).unwrap();
        assert_eq!(columns.len(), 1, "{columns:?}");
        assert_eq!(columns[0].0, "amount");
        assert_eq!(columns[0].1, Some(custom));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn column_formats_are_read_back_from_export_styles() {
        use crate::layout::NumberFormat;
        let path = temp_path("column-formats.xlsx");
        let sheet = Sheet {
            name: "formats".to_string(),
            headers: vec![
                "amount".into(),
                "rate".into(),
                "when".into(),
                "label".into(),
                "sci".into(),
                "money".into(),
                "frac".into(),
                "pctg".into(),
                "pct0".into(),
                "ampm".into(),
                "ampms".into(),
                "ampmh".into(),
                "shortdate".into(),
                "shortdt".into(),
                "shortdts".into(),
                "dashdate".into(),
                "dashdt".into(),
                "dashdts".into(),
                "shortampm".into(),
                "shortampms".into(),
                "dashampm".into(),
                "dashampms".into(),
                "isoampm".into(),
                "isoampms".into(),
                "daydate".into(),
                "padshort".into(),
            ],
            rows: vec![
                vec![
                    "1234.5".into(),
                    "0.123".into(),
                    "2024-01-02".into(),
                    "x".into(),
                    "1234.5".into(),
                    "-1234.5".into(),
                    "1.25".into(),
                    "12345.6".into(),
                    "12345.6".into(),
                    "13:04:05".into(),
                    "13:04:05".into(),
                    "13:04:05".into(),
                    "2024-01-03".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03 13:04:05".into(),
                    "2024-01-03".into(),
                    "2024-01-03".into(),
                ],
                vec![
                    "99.5".into(),
                    "0.5".into(),
                    "2024-01-03".into(),
                    "y".into(),
                    "9.5".into(),
                    "9.5".into(),
                    "1.25".into(),
                ],
            ],
        };
        write_sheets_with_formats(
            &path,
            &[sheet],
            &[vec![
                NumberFormat::parse("#,##0.00").unwrap(),
                NumberFormat::parse("0.0%").unwrap(),
                NumberFormat::parse("yyyy-mm-dd").unwrap(),
                NumberFormat::parse("plain").unwrap(),
                NumberFormat::parse("0.00E+00").unwrap(),
                NumberFormat::parse("$#,##0.00;($#,##0.00)").unwrap(),
                NumberFormat::parse("# ?/?").unwrap(),
                NumberFormat::parse("#,##0.0%").unwrap(),
                NumberFormat::parse("#,##0%").unwrap(),
                NumberFormat::parse("h:mm AM/PM").unwrap(),
                NumberFormat::parse("h:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("hh AM/PM").unwrap(),
                NumberFormat::parse("m/d/yy").unwrap(),
                NumberFormat::parse("m/d/yy h:mm").unwrap(),
                NumberFormat::parse("m/d/yy h:mm:ss").unwrap(),
                NumberFormat::parse("yy-mm-dd").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm:ss").unwrap(),
                NumberFormat::parse("m/d/yy h:mm AM/PM").unwrap(),
                NumberFormat::parse("m/d/yy h:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm AM/PM").unwrap(),
                NumberFormat::parse("yy-mm-dd h:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("yyyy-mm-dd hh:mm AM/PM").unwrap(),
                NumberFormat::parse("yyyy-mm-dd hh:mm:ss AM/PM").unwrap(),
                NumberFormat::parse("d/m/yyyy").unwrap(),
                NumberFormat::parse("mm/dd/yy").unwrap(),
            ]],
        )
        .unwrap();
        let columns = xlsx_column_formats(&path, None).unwrap();
        assert_eq!(columns.len(), 26, "{columns:?}");
        assert_eq!(columns[0].0, "amount");
        assert_eq!(columns[0].1, Some(NumberFormat::parse("#,##0.00").unwrap()));
        assert_eq!(columns[1].1, Some(NumberFormat::parse("0.0%").unwrap()));
        assert_eq!(
            columns[2].1,
            Some(NumberFormat::parse("yyyy-mm-dd").unwrap())
        );
        assert_eq!(columns[6].1, Some(NumberFormat::parse("# ?/?").unwrap()));
        assert_eq!(columns[3].1, None);
        assert_eq!(columns[4].1, Some(NumberFormat::parse("0.00E+00").unwrap()));
        assert_eq!(
            columns[5].1,
            Some(NumberFormat::parse("$#,##0.00;($#,##0.00)").unwrap())
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sanitises_sheet_names() {
        assert_eq!(workbook_sheet_name(Path::new("a:b*.csv")), "a_b_");
        assert_eq!(workbook_sheet_name(Path::new("")), "Sheet1");
    }
}
