//! Transcoding and workbook extraction. `--all-sheets` writes one CSV per
//! worksheet; the single-sheet path stays the default.
use crate::{
    check_input_exists, check_output, parse_delimiter, print_command_help, refuse_existing_output,
    report_failure, spawn_reporter, Parser,
};
use csvx_core::encoding::{parse_name, TextEncoding};
use csvx_core::*;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

pub(crate) fn parse_column_formats(
    text: &str,
    raw: bool,
) -> Result<Vec<(String, csvx_core::layout::NumberFormat)>, String> {
    let mut formats = Vec::new();
    for spec in split_format_specs(text) {
        let (column, code) = spec
            .split_once(':')
            .ok_or_else(|| format!("number format {spec:?} needs column:format-code"))?;
        let column = column.trim().to_string();
        if column.is_empty() {
            return Err(format!("number format {spec:?} needs a column"));
        }
        if formats.iter().any(|(name, _)| name == &column) {
            return Err(format!("number format column {column:?} is repeated"));
        }
        let format = if raw {
            csvx_core::layout::NumberFormat::parse_raw(code)
        } else {
            csvx_core::layout::NumberFormat::parse(code.trim())
        }
        .map_err(|error| format!("number format {column:?}: {error}"))?;
        formats.push((column, format));
    }
    if formats.is_empty() {
        return Err("--number-format needs at least one column:format-code".to_string());
    }
    Ok(formats)
}

fn parse_data_validations(text: &str) -> Result<Vec<csvx_core::xlsx::DataValidation>, String> {
    let mut validations = Vec::new();
    for raw in split_format_specs(text) {
        let (column, values) = raw
            .split_once(':')
            .ok_or_else(|| format!("data validation {raw:?} needs column:value,value"))?;
        let column = column.trim().to_string();
        if column.is_empty() {
            return Err(format!("data validation {raw:?} needs a column"));
        }
        if validations
            .iter()
            .any(|validation: &csvx_core::xlsx::DataValidation| validation.column == column)
        {
            return Err(format!("data validation column {column:?} is repeated"));
        }
        let values: Vec<String> = values
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .collect();
        if values.is_empty() {
            return Err(format!(
                "data validation {column:?} needs at least one value"
            ));
        }
        validations.push(csvx_core::xlsx::DataValidation {
            column,
            values,
            formula: None,
            prompt_title: None,
            prompt_message: None,
            error_title: None,
            error_message: None,
            allow_blank: false,
            numeric: None,
            error_style: None,
            list_range: None,
        });
    }
    if validations.is_empty() {
        return Err("--data-validation needs at least one column:values".to_string());
    }
    Ok(validations)
}

fn parse_validation_formulas(text: &str) -> Result<Vec<csvx_core::xlsx::DataValidation>, String> {
    let mut validations = Vec::new();
    for raw in split_format_specs(text) {
        let (column, formula) = raw
            .split_once(':')
            .ok_or_else(|| format!("data validation formula {raw:?} needs column:formula"))?;
        let column = column.trim().to_string();
        let formula = formula.trim().to_string();
        if column.is_empty() || formula.is_empty() {
            return Err(format!(
                "data validation formula {raw:?} needs column:formula"
            ));
        }
        if validations
            .iter()
            .any(|validation: &csvx_core::xlsx::DataValidation| validation.column == column)
        {
            return Err(format!("data validation column {column:?} is repeated"));
        }
        validations.push(csvx_core::xlsx::DataValidation {
            column,
            values: Vec::new(),
            formula: Some(formula),
            prompt_title: None,
            prompt_message: None,
            error_title: None,
            error_message: None,
            allow_blank: false,
            numeric: None,
            error_style: None,
            list_range: None,
        });
    }
    Ok(validations)
}

fn parse_numeric_validations(
    text: &str,
    kind: csvx_core::xlsx::NumericKind,
    flag: &str,
) -> Result<Vec<csvx_core::xlsx::DataValidation>, String> {
    let mut validations = Vec::new();
    for raw in split_format_specs(text) {
        let (column, bounds) = raw
            .split_once(':')
            .ok_or_else(|| format!("{flag} {raw:?} needs column:min,max"))?;
        let column = column.trim().to_string();
        if column.is_empty() {
            return Err(format!("{flag} {raw:?} needs a column"));
        }
        if validations
            .iter()
            .any(|validation: &csvx_core::xlsx::DataValidation| validation.column == column)
        {
            return Err(format!("data validation column {column:?} is repeated"));
        }
        let mut parts = bounds.split(',');
        let min = parts.next().map(str::trim).filter(|part| !part.is_empty());
        let max = match (parts.next(), parts.next()) {
            (Some(max), None) => max.trim().to_string(),
            (Some(_), Some(_)) => {
                return Err(format!("{flag} {column:?} needs exactly min,max"));
            }
            (None, _) => String::new(),
        };
        if min.is_none() && max.is_empty() {
            return Err(format!("{flag} {column:?} needs a min or max bound"));
        }
        validations.push(csvx_core::xlsx::DataValidation {
            column,
            values: Vec::new(),
            formula: None,
            prompt_title: None,
            prompt_message: None,
            error_title: None,
            error_message: None,
            allow_blank: false,
            numeric: Some(csvx_core::xlsx::NumericValidation {
                kind,
                min: min.map(str::to_string),
                max: (!max.is_empty()).then_some(max),
            }),
            error_style: None,
            list_range: None,
        });
    }
    if validations.is_empty() {
        return Err(format!("{flag} needs at least one column:min,max"));
    }
    Ok(validations)
}

fn merge_numeric_validations(
    validations: &mut Vec<csvx_core::xlsx::DataValidation>,
    text: &str,
    kind: csvx_core::xlsx::NumericKind,
    flag: &str,
) -> Result<(), String> {
    for numeric in parse_numeric_validations(text, kind, flag)? {
        if validations.iter().any(|v| v.column == numeric.column) {
            return Err(format!(
                "data validation column {:?} is repeated",
                numeric.column
            ));
        }
        validations.push(numeric);
    }
    Ok(())
}

fn merge_validation_ranges(
    validations: &mut Vec<csvx_core::xlsx::DataValidation>,
    text: &str,
) -> Result<(), String> {
    for validation in parse_validation_ranges(text)? {
        if validations.iter().any(|v| v.column == validation.column) {
            return Err(format!(
                "data validation column {:?} is repeated",
                validation.column
            ));
        }
        validations.push(validation);
    }
    Ok(())
}

fn parse_validation_ranges(text: &str) -> Result<Vec<csvx_core::xlsx::DataValidation>, String> {
    let mut validations = Vec::new();
    for raw in split_format_specs(text) {
        let (column, range) = raw
            .split_once(':')
            .ok_or_else(|| format!("data validation range {raw:?} needs column:range"))?;
        let column = column.trim().to_string();
        let range = range.trim().to_string();
        if column.is_empty() || range.is_empty() {
            return Err(format!("data validation range {raw:?} needs column:range"));
        }
        if validations
            .iter()
            .any(|validation: &csvx_core::xlsx::DataValidation| validation.column == column)
        {
            return Err(format!("data validation column {column:?} is repeated"));
        }
        validations.push(csvx_core::xlsx::DataValidation {
            column,
            values: Vec::new(),
            formula: None,
            prompt_title: None,
            prompt_message: None,
            error_title: None,
            error_message: None,
            allow_blank: false,
            numeric: None,
            error_style: None,
            list_range: Some(range),
        });
    }
    if validations.is_empty() {
        return Err("--data-validation-range needs at least one column:range".to_string());
    }
    Ok(validations)
}

fn parse_validation_error_styles(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut styles = Vec::new();
    for raw in split_format_specs(text) {
        let (column, style) = raw
            .split_once(':')
            .ok_or_else(|| format!("data validation error style {raw:?} needs column:style"))?;
        let column = column.trim().to_string();
        let style = style.trim().to_ascii_lowercase();
        if column.is_empty() {
            return Err(format!(
                "data validation error style {raw:?} needs a column"
            ));
        }
        if !matches!(style.as_str(), "stop" | "warning" | "information") {
            return Err(format!(
                "data validation error style for {column:?} must be stop, warning, or information"
            ));
        }
        if styles.iter().any(|(name, _)| name == &column) {
            return Err(format!(
                "data validation error style column {column:?} is repeated"
            ));
        }
        styles.push((column, style));
    }
    Ok(styles)
}

fn parse_column_widths(text: &str) -> Result<Vec<(String, f64)>, String> {
    let mut widths = Vec::new();
    for raw in split_format_specs(text) {
        let (column, width) = raw
            .split_once(':')
            .ok_or_else(|| format!("column width {raw:?} needs column:width"))?;
        let column = column.trim().to_string();
        if column.is_empty() {
            return Err(format!("column width {raw:?} needs a column"));
        }
        if widths.iter().any(|(name, _)| name == &column) {
            return Err(format!("column width {column:?} is repeated"));
        }
        let width: f64 = width
            .trim()
            .parse()
            .map_err(|_| format!("column width for {column:?} is not a number"))?;
        if !(0.5..=255.0).contains(&width) {
            return Err(format!("column width for {column:?} must be 0.5..=255"));
        }
        widths.push((column, width));
    }
    if widths.is_empty() {
        return Err("--col-width needs at least one column:width".to_string());
    }
    Ok(widths)
}

fn parse_validation_prompts(text: &str) -> Result<Vec<(String, String, String)>, String> {
    let mut prompts = Vec::new();
    for raw in split_format_specs(text) {
        let (column, body) = raw
            .split_once(':')
            .ok_or_else(|| format!("validation prompt {raw:?} needs column:title|message"))?;
        let column = column.trim().to_string();
        let (title, message) = body
            .split_once('|')
            .ok_or_else(|| format!("validation prompt {raw:?} needs title|message"))?;
        if column.is_empty() {
            return Err(format!("validation prompt {raw:?} needs a column"));
        }
        if prompts.iter().any(|(name, _, _)| name == &column) {
            return Err(format!("validation prompt column {column:?} is repeated"));
        }
        prompts.push((column, title.trim().to_string(), message.trim().to_string()));
    }
    if prompts.is_empty() {
        return Err("--data-validation-prompt needs column:title|message".to_string());
    }
    Ok(prompts)
}

/// Split `a:fmt;b:fmt` on semicolons that are not inside an accounting `(...)`.
fn projected_validation_bound(kind: &str, value: &Option<String>) -> Option<String> {
    let value = value.as_deref()?;
    let pattern = match kind {
        "date" => "yyyy-mm-dd",
        "time" => "hh:mm:ss",
        _ => return Some(value.to_string()),
    };
    Some(
        csvx_core::layout::NumberFormat::DateTime {
            pattern: pattern.to_string(),
        }
        .render(value),
    )
}

fn color_name(argb: &str) -> Option<&'static str> {
    match argb {
        "FFFFC7CE" => Some("red"),
        "FFFFEB9C" => Some("amber"),
        "FFC6EFCE" => Some("green"),
        "FFBDD7EE" => Some("blue"),
        _ => None,
    }
}

fn parse_cell_ref(text: &str) -> Option<(u32, u32)> {
    let letters: String = text
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let digits: String = text.chars().skip(letters.len()).collect();
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    let mut column = 0u32;
    for ch in letters.chars() {
        column = column * 26 + (ch.to_ascii_uppercase() as u32 - 'A' as u32 + 1);
    }
    let row: u32 = digits.parse().ok()?;
    Some((column, row))
}

fn format_cell_ref(column: u32, row: u32) -> String {
    let mut name = String::new();
    let mut value = column;
    while value > 0 {
        let digit = ((value - 1) % 26) as u8;
        name.insert(0, (b'A' + digit) as char);
        value = (value - 1) / 26;
    }
    format!("{name}{row}")
}

/// Expand `A1,C3` / `A1:B4` style tokens into individual cell references.
fn expand_cell_tokens(cells: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for token in cells
        .split(',')
        .map(|cell| cell.trim().to_ascii_uppercase())
    {
        if token.is_empty() {
            continue;
        }
        match token.split_once(':') {
            Some((start, end)) => {
                let (Some(a), Some(b)) = (parse_cell_ref(start), parse_cell_ref(end)) else {
                    out.push(token);
                    continue;
                };
                for row in a.1.min(b.1)..=a.1.max(b.1) {
                    for col in a.0.min(b.0)..=a.0.max(b.0) {
                        out.push(format_cell_ref(col, row));
                    }
                }
            }
            None => out.push(token),
        }
    }
    out.sort();
    out.dedup();
    out
}
fn json_optional(value: &Option<String>) -> String {
    match value {
        Some(value) => json_string(value),
        None => "null".to_string(),
    }
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control < ' ' => out.push_str(&format!("\\u{:04x}", control as u32)),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn split_format_specs(text: &str) -> Vec<&str> {
    let mut specs = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                // The `;` in `positive;(negative)` belongs to the accounting code,
                // not to the separator between columns.
                let next = text[index + 1..].trim_start().chars().next();
                if next == Some('(') {
                    continue;
                }
                if !text[start..index].trim().is_empty() {
                    specs.push(&text[start..index]);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    if !text[start..].trim().is_empty() {
        specs.push(&text[start..]);
    }
    specs
}

fn safe_sheet_file_name(name: &str) -> String {
    let mut out = String::new();
    for character in name.chars() {
        if character.is_control()
            || matches!(
                character,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
            )
        {
            out.push('_');
        } else {
            out.push(character);
        }
    }
    let trimmed = out.trim_matches([' ', '.']);
    if trimmed.is_empty() {
        "sheet".to_string()
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn parse_highlight_rules(
    text: &str,
) -> Result<Vec<csvx_core::xlsx::ConditionalRule>, String> {
    let mut rules = Vec::new();
    for raw in text.split(';').filter(|raw| !raw.trim().is_empty()) {
        let (head, color) = raw.rsplit_once(':').ok_or_else(|| {
            format!("highlight rule {raw:?} needs a color (e.g. amount>1000:red)")
        })?;
        let color = color.trim().to_ascii_lowercase();
        if !matches!(
            color.as_str(),
            "red" | "amber" | "yellow" | "green" | "blue"
        ) {
            return Err(format!(
                "unsupported highlight color {color:?}; use red/amber/green/blue"
            ));
        }
        // Rank form: amount:top3:green / amount:bottom2:red.
        if let Some((column, rank)) = head.split_once(':') {
            let column = column.trim().to_string();
            let rank_spec = rank.trim().to_ascii_lowercase();
            let (operator, number) = if let Some(number) = rank_spec.strip_prefix("top") {
                ("top", number)
            } else if let Some(number) = rank_spec.strip_prefix("bottom") {
                ("bottom", number)
            } else {
                return Err(format!(
                    "highlight rule {raw:?}: expected topN/bottomN (e.g. amount:top3:green)"
                ));
            };
            let number: usize = number
                .trim()
                .parse()
                .map_err(|_| format!("highlight rule {raw:?}: rank must be a positive integer"))?;
            if number == 0 {
                return Err(format!(
                    "highlight rule {raw:?}: rank must be greater than 0"
                ));
            }
            if column.is_empty() {
                return Err(format!("highlight rule {raw:?} needs a column"));
            }
            rules.push(csvx_core::xlsx::ConditionalRule {
                column,
                operator: operator.to_string(),
                value: number.to_string(),
                color,
            });
            continue;
        }
        let (operator, (column, value)) = ["!=", ">=", "<=", ">", "<", "="]
            .iter()
            .find_map(|operator| {
                head.split_once(*operator)
                    .filter(|(_, value)| !value.trim().is_empty())
                    .map(|(column, value)| (*operator, (column, value)))
            })
            .ok_or_else(|| format!("highlight rule {head:?} needs an operator"))?;
        let column = column.trim().to_string();
        if column.is_empty() {
            return Err(format!("highlight rule {head:?} needs a column"));
        }
        rules.push(csvx_core::xlsx::ConditionalRule {
            column,
            operator: operator.to_string(),
            value: value.trim().to_string(),
            color,
        });
    }
    if rules.is_empty() {
        return Err("--highlight needs at least one rule".to_string());
    }
    Ok(rules)
}

pub(crate) fn cmd_convert(args: &[String]) -> i32 {
    let mut p = Parser::new(args);
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    // 覆盖是数据丢失：默认拒绝，明确说了才替换（与 export/filter/六个写出命令同一措辞）。
    let mut overwrite = false;
    let mut from = "auto".to_string();
    let mut to = "utf-8".to_string();
    let mut convert_format: Option<String> = None;
    let mut sheet: Option<String> = None;
    let mut all_sheets = false;
    let mut highlight: Option<String> = None;
    let mut number_format: Option<String> = None;
    let mut number_format_raw: Option<String> = None;
    let mut no_freeze = false;
    let mut no_auto_filter = false;
    let mut data_validation: Option<String> = None;
    let mut data_validation_whole: Option<String> = None;
    let mut data_validation_decimal: Option<String> = None;
    let mut data_validation_error_style: Option<String> = None;
    let mut data_validation_range: Option<String> = None;
    let mut data_validation_date: Option<String> = None;
    let mut data_validation_time: Option<String> = None;
    let mut data_validation_blank = false;
    let mut protect_sheet = false;
    let mut protect_password: Option<String> = None;
    let mut data_validation_formula: Option<String> = None;
    let mut protect_objects = true;
    let mut protect_scenarios = true;
    let mut column_width: Option<String> = None;
    let mut data_validation_prompt: Option<String> = None;
    let mut data_validation_error: Option<String> = None;
    let mut show_formats = false;
    let mut formats_json = false;
    let mut protection = false;
    let mut validations = false;
    let mut formulas = false;
    let mut conditional_formats = false;
    let mut sheet_view = false;
    let mut validation_checks = false;
    let mut highlight_text = false;
    let mut show_headers = false;
    let mut merged_ranges = false;
    let mut column_widths = false;
    let mut row_heights = false;
    let mut sheet_visibility = false;
    let mut properties = false;
    let mut page_setup = false;
    let mut print_layout = false;
    let mut header_footer = false;
    let mut outline = false;
    let mut break_lines = false;
    let mut cell_values = false;
    let mut tabs = false;
    let mut comments = false;
    let mut links = false;
    let mut names = false;
    let mut dimension = false;
    let mut charts = false;
    let mut hidden = false;
    let mut theme = false;
    let mut theme_accent: Option<String> = None;
    let mut theme_font: Option<String> = None;
    let mut style_cells: Option<String> = None;
    let mut style_specs: Vec<csvx_core::xlsx::CellStyleSpec> = Vec::new();
    let mut align_cells: Option<String> = None;
    let mut border_cells: Option<String> = None;
    let mut align_specs: Vec<csvx_core::xlsx::CellAlignmentSpec> = Vec::new();
    let mut sheets = false;
    let mut images = false;
    let mut tables = false;
    let mut pivots = false;
    let mut caches = false;
    let mut font_colors: Vec<(String, String)> = Vec::new();
    let mut rename_sheet: Option<(String, String)> = None;
    let mut border_specs: Vec<(String, String, String)> = Vec::new();
    let mut image_specs: Vec<(String, String)> = Vec::new();
    let mut table_name: Option<String> = None;
    let mut table_range: Option<String> = None;
    let mut unmerge_ranges: Vec<String> = Vec::new();
    let mut copy_sheet: Option<(String, String)> = None;
    let mut delete_sheet: Option<String> = None;
    let mut check_rules: Vec<(String, String, String)> = Vec::new();
    let mut clear_checks: Vec<String> = Vec::new();
    let mut pivot_name: Option<String> = None;
    let mut pivot_range: Option<String> = None;
    let mut pivot_source: Option<String> = None;
    let mut pivot_row: Option<String> = None;
    let mut pivot_data: Option<String> = None;
    let mut active_sheet: Option<String> = None;
    let mut show_all_sheets = false;
    let mut clear_filter = false;
    let mut remove_image: Option<String> = None;
    let mut remove_chart: Option<String> = None;
    let mut move_image: Option<(String, String)> = None;
    let mut move_chart: Option<(String, String)> = None;
    let mut zoom: Option<u32> = None;
    let mut hide_gridlines = false;
    let mut show_gridlines = false;
    let mut clear_header_footer = false;
    let mut clear_print_area = false;
    let mut remove_link: Option<String> = None;
    let mut clear_validation: Option<String> = None;
    let mut unprotect_sheet = false;
    let mut remove_comment: Option<String> = None;
    let mut remove_name: Option<String> = None;
    let mut rename_name: Option<(String, String)> = None;
    let mut resize_image: Option<(String, u32, u32)> = None;
    let mut resize_chart: Option<(String, u32, u32)> = None;
    let mut row_breaks: Vec<u32> = Vec::new();
    let mut print_titles: Option<String> = None;
    let mut col_breaks: Vec<u32> = Vec::new();
    let mut right_to_left = false;
    let mut clear_properties = false;
    let mut set_chart_title: Option<(String, String)> = None;
    let mut set_formula: Option<(String, String)> = None;
    let mut clear_formula: Option<String> = None;
    let mut top_left: Option<String> = None;
    let mut image_alt: Option<(String, String)> = None;
    let mut replace_image: Option<(String, String)> = None;
    let mut set_row_heights: Vec<(u64, f64)> = Vec::new();
    let mut batch_hide_rows: Vec<u64> = Vec::new();
    let mut custom_props: Vec<(String, String)> = Vec::new();
    let mut add_sheets: Vec<String> = Vec::new();
    let mut insert_columns: Vec<u32> = Vec::new();
    let mut set_cells: Vec<(String, String)> = Vec::new();
    let mut delete_rows: Vec<u64> = Vec::new();
    let mut delete_columns: Vec<u32> = Vec::new();
    let mut insert_rows: Vec<u64> = Vec::new();
    let mut number_formats: Vec<(Vec<String>, String)> = Vec::new();
    let mut cell_fonts: Vec<(Vec<String>, String)> = Vec::new();
    let mut auto_filter: Option<String> = None;
    let mut chart_legends: Vec<(String, String)> = Vec::new();
    let mut chart_axis_titles: Vec<(String, String, String)> = Vec::new();
    let mut chart_data_labels: Vec<(String, bool)> = Vec::new();
    let mut chart_series_colors: Vec<(String, u32, String)> = Vec::new();
    let mut chart_types: Vec<(String, String)> = Vec::new();
    let mut chart_series_names: Vec<(String, u32, String)> = Vec::new();
    let mut chart_gridlines: Vec<(String, String, bool)> = Vec::new();
    let mut chart_tick_labels: Vec<(String, String, String)> = Vec::new();
    let mut chart_axis_visible: Vec<(String, String, bool)> = Vec::new();
    let mut chart_overlaps: Vec<(String, i32)> = Vec::new();
    let mut chart_gap_widths: Vec<(String, u32)> = Vec::new();
    let mut chart_plot_colors: Vec<(String, String)> = Vec::new();
    let mut chart_bar_directions: Vec<(String, String)> = Vec::new();
    let mut chart_smooths: Vec<(String, bool)> = Vec::new();
    let mut chart_line_widths: Vec<(String, u32)> = Vec::new();
    let mut check_icons: Vec<(String, String)> = Vec::new();
    let mut chart_markers: Vec<(String, u32, String)> = Vec::new();
    let mut check_tops: Vec<(String, u32, String)> = Vec::new();
    let mut chart_trendlines: Vec<(String, u32, String)> = Vec::new();
    let mut check_duplicates: Vec<(String, String)> = Vec::new();
    let mut check_aboves: Vec<(String, String)> = Vec::new();
    let mut check_texts: Vec<(String, String, String)> = Vec::new();
    let mut chart_inverts: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_positions: Vec<(String, u32, String)> = Vec::new();
    let mut sparklines: Vec<(Option<String>, String, String, String)> = Vec::new();
    let mut sparkline_colors: Vec<(String, String, String)> = Vec::new();
    let mut clear_sparklines = false;
    let mut list_sparklines = false;
    let mut list_sparklines_json = false;
    let mut sparkline_markers: Option<bool> = None;
    let mut sparkline_width: Option<f64> = None;
    let mut sparkline_highlights: Vec<(String, bool)> = Vec::new();
    let mut sparkline_date_axis: Option<bool> = None;
    let mut sparkline_empty_cells: Option<String> = None;
    let mut sparkline_axis_range: Option<(Option<f64>, Option<f64>)> = None;
    let mut sparkline_hidden: Option<bool> = None;
    let mut sparkline_axis_types: Option<(Option<String>, Option<String>)> = None;
    let mut sparkline_x_axis: Option<bool> = None;
    let mut show_sparkline_options = false;
    let mut show_freeze: Option<Option<String>> = None;
    let mut show_cell_format: Vec<String> = Vec::new();
    let mut show_cell_format_sheet: Option<String> = None;
    let mut list_conditional_formats = false;
    let mut list_conditional_formats_json = false;
    let mut list_data_validations = false;
    let mut list_data_validations_json = false;
    let mut list_hyperlinks = false;
    let mut list_hyperlinks_json = false;
    let mut clear_defined_names = false;
    let mut clear_page_margins = false;
    let mut protect_lock_actions: Vec<String> = Vec::new();
    let mut protect_unlock_actions: Vec<String> = Vec::new();
    let mut set_protection_hash: Option<String> = None;
    let mut clear_protection_password = false;
    let mut workbook_protection = false;
    let mut set_workbook_protection: Vec<String> = Vec::new();
    let mut workbook_password_hash: Option<String> = None;
    let mut clear_workbook_protection = false;
    let mut remove_custom_prop: Option<String> = None;
    let mut read_custom_props = false;
    let mut custom_prop_numbers: Vec<(String, f64)> = Vec::new();
    let mut custom_prop_bools: Vec<(String, bool)> = Vec::new();
    let mut custom_prop_dates: Vec<(String, String)> = Vec::new();
    let mut default_col_width: Option<f64> = None;
    let mut default_row_height: Option<f64> = None;
    let mut read_sheet_format = false;
    let mut clear_sheet_format = false;
    let mut add_page_breaks: Vec<u32> = Vec::new();
    let mut add_col_breaks: Vec<u32> = Vec::new();
    let mut freeze_rows: Option<u32> = None;
    let mut freeze_cols: Option<u32> = None;
    let mut auto_width = false;
    let mut auto_row_height = false;
    let mut select_cell: Option<String> = None;
    let mut remove_tab_colors: Vec<String> = Vec::new();
    let mut clear_tab_colors = false;
    let mut remove_defined_names: Vec<String> = Vec::new();
    let mut add_defined_names: Vec<(String, String)> = Vec::new();
    let mut retarget_links: Vec<(String, String)> = Vec::new();
    let mut comment_texts: Vec<(String, String)> = Vec::new();
    let mut rename_defined_names: Vec<(String, String)> = Vec::new();
    let mut defined_name_scope: Option<String> = None;
    let mut list_tab_colors = false;
    let mut list_tables = false;
    let mut list_tables_json = false;
    let mut list_images = false;
    let mut list_images_json = false;
    let mut list_charts = false;
    let mut list_charts_json = false;
    let mut list_pivots = false;
    let mut clear_conditional_range: Option<String> = None;
    let mut remove_conditional_rules: Vec<(String, usize)> = Vec::new();
    let mut list_merges = false;
    let mut show_print_layout = false;
    let mut show_core_props = false;
    let mut list_sheet_visibility = false;
    let mut table_styles: Vec<(String, String)> = Vec::new();
    let mut remove_tables: Vec<String> = Vec::new();
    let mut table_stripes: Vec<(String, bool, bool)> = Vec::new();
    let mut remove_pivots: Vec<String> = Vec::new();
    let mut list_page_breaks = false;
    let mut list_page_breaks_json = false;
    let mut list_pivot_caches = false;
    let mut clear_data_validations = false;
    let mut clear_all_conditional_formats = false;
    let mut clear_outlines = false;
    let mut clear_hyperlinks = false;
    let mut clear_comments = false;
    let mut sheet_states: Vec<(String, String)> = Vec::new();
    let mut col_outlines: Vec<(String, u32, bool)> = Vec::new();
    let mut row_outlines: Vec<(String, u32, bool)> = Vec::new();
    let mut show_outline = false;
    let mut freeze_panes: Option<(Option<String>, u32, u32, String)> = None;
    let mut clear_freeze = false;
    let mut clear_sparkline_options = false;
    let mut clear_sparkline_colors = false;
    let mut retarget_sparklines: Vec<(usize, String, String)> = Vec::new();
    let mut remove_sparklines: Vec<usize> = Vec::new();
    let mut sparkline_kind: Option<String> = None;
    let mut chart_point_labels: Vec<(String, u32, u32, bool)> = Vec::new();
    let mut clear_breaks = false;
    let mut chart_crosses: Vec<(String, String, String)> = Vec::new();
    let mut chart_grid_colors: Vec<(String, String, String)> = Vec::new();
    let mut chart_grid_dashes: Vec<(String, String, String)> = Vec::new();
    let mut chart_label_colors: Vec<(String, u32, String)> = Vec::new();
    let mut chart_plot_borders: Vec<(String, String)> = Vec::new();
    let mut chart_error_bars: Vec<(String, u32, f64)> = Vec::new();
    let mut chart_area_borders: Vec<(String, String)> = Vec::new();
    let mut check_text_edges: Vec<(String, String, String, String)> = Vec::new();
    let mut chart_legend_colors: Vec<(String, String)> = Vec::new();
    let mut chart_title_colors: Vec<(String, String)> = Vec::new();
    let mut chart_axis_colors: Vec<(String, String, String)> = Vec::new();
    let mut chart_label_formats: Vec<(String, u32, String)> = Vec::new();
    let mut chart_legend_sizes: Vec<(String, f64)> = Vec::new();
    let mut chart_legend_fonts: Vec<(String, String)> = Vec::new();
    let mut chart_title_sizes: Vec<(String, f64)> = Vec::new();
    let mut chart_title_fonts: Vec<(String, String)> = Vec::new();
    let mut chart_label_separators: Vec<(String, u32, String)> = Vec::new();
    let mut chart_title_borders: Vec<(String, String)> = Vec::new();
    let mut chart_label_leaders: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_legend_keys: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_series_names: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_category_names: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_percents: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_bubbles: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_values: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_fonts: Vec<(String, u32, String)> = Vec::new();
    let mut chart_label_sizes: Vec<(String, u32, f64)> = Vec::new();
    let mut chart_label_borders: Vec<(String, u32, String)> = Vec::new();
    let mut chart_label_fills: Vec<(String, u32, String)> = Vec::new();
    let mut chart_label_widths: Vec<(String, u32, f64)> = Vec::new();
    let mut chart_label_dashes: Vec<(String, u32, String)> = Vec::new();
    let mut chart_label_rotations: Vec<(String, u32, f64)> = Vec::new();
    let mut chart_label_wraps: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_anchors: Vec<(String, u32, String)> = Vec::new();
    let mut chart_label_aligns: Vec<(String, u32, String)> = Vec::new();
    let mut chart_label_spacings: Vec<(String, u32, u16)> = Vec::new();
    let mut chart_label_char_spacings: Vec<(String, u32, f64)> = Vec::new();
    let mut chart_label_underlines: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_strikes: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_baselines: Vec<(String, u32, i16)> = Vec::new();
    let mut chart_label_bolds: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_italics: Vec<(String, u32, bool)> = Vec::new();
    let mut chart_label_text_alphas: Vec<(String, u32, u8)> = Vec::new();
    let mut chart_label_alphas: Vec<(String, u32, u8)> = Vec::new();
    let mut print_area: Option<String> = None;
    let mut orientation: Option<String> = None;
    let mut paper_size: Option<u32> = None;
    let mut fit_to_width: Option<u32> = None;
    let mut fit_to_height: Option<u32> = None;
    let mut scale: Option<u32> = None;
    let mut margin_left: Option<f64> = None;
    let mut margin_right: Option<f64> = None;
    let mut margin_top: Option<f64> = None;
    let mut margin_bottom: Option<f64> = None;
    let mut margin_header: Option<f64> = None;
    let mut margin_footer: Option<f64> = None;
    let mut header_text: Option<String> = None;
    let mut footer_text: Option<String> = None;
    let mut outline_rows: Vec<String> = Vec::new();
    let mut tab_color: Option<String> = None;
    let mut comment_specs: Vec<String> = Vec::new();
    let mut comment_author: Option<String> = None;
    let mut rewrite_comment_author: Option<String> = None;
    let mut link_specs: Vec<String> = Vec::new();
    let mut chart_kind: Option<String> = None;
    let mut chart_title: Option<String> = None;
    let mut chart_categories: Option<String> = None;
    let mut chart_series: Vec<String> = Vec::new();
    let mut hide_rows: Vec<u32> = Vec::new();
    let mut hide_columns: Vec<String> = Vec::new();
    let mut title: Option<String> = None;
    let mut author: Option<String> = None;
    let mut merges: Vec<String> = Vec::new();
    let mut hide_sheets: Vec<String> = Vec::new();
    let mut delim = "comma".to_string();
    let mut quiet = false;

    while let Some(arg) = p.next() {
        match arg.as_str() {
            "--overwrite" => overwrite = true,
            "-o" | "--out" => match p.value("--out") {
                Ok(v) => out = Some(PathBuf::from(v)),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--format" => match p.value("--format") {
                Ok(v) => convert_format = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--highlight" => match p.value("--highlight") {
                Ok(v) => highlight = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--all-sheets" => all_sheets = true,
            "--no-freeze" => no_freeze = true,
            "--no-auto-filter" => no_auto_filter = true,
            "--data-validation-error" => match p.value("--data-validation-error") {
                Ok(v) => data_validation_error = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-blank" => data_validation_blank = true,
            "--protect-sheet" => protect_sheet = true,
            "--protect-sheet-allow-objects" => protect_objects = false,
            "--protect-sheet-allow-scenarios" => protect_scenarios = false,
            "--protect-sheet-password" => match p.value("--protect-sheet-password") {
                Ok(v) => protect_password = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--col-width" => match p.value("--col-width") {
                Ok(v) => column_width = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-prompt" => match p.value("--data-validation-prompt") {
                Ok(v) => data_validation_prompt = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation" => match p.value("--data-validation") {
                Ok(v) => data_validation = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-formula" => match p.value("--data-validation-formula") {
                Ok(v) => data_validation_formula = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-whole" => match p.value("--data-validation-whole") {
                Ok(v) => data_validation_whole = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-decimal" => match p.value("--data-validation-decimal") {
                Ok(v) => data_validation_decimal = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-error-style" => match p.value("--data-validation-error-style") {
                Ok(v) => data_validation_error_style = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-range" => match p.value("--data-validation-range") {
                Ok(v) => data_validation_range = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-date" => match p.value("--data-validation-date") {
                Ok(v) => data_validation_date = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--data-validation-time" => match p.value("--data-validation-time") {
                Ok(v) => data_validation_time = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--formats" => show_formats = true,
            "--protection" => protection = true,
            "--validations" => validations = true,
            "--formulas" => formulas = true,
            "--conditional-formats" => conditional_formats = true,
            "--sheet-view" => sheet_view = true,
            "--checks" => validation_checks = true,
            "--highlight-text" => highlight_text = true,
            "--headers" => show_headers = true,
            "--merged" => merged_ranges = true,
            "--widths" => column_widths = true,
            "--heights" => row_heights = true,
            "--visibility" => sheet_visibility = true,
            "--properties" => properties = true,
            "--page-setup" => page_setup = true,
            "--print-layout" => print_layout = true,
            "--header-footer" => header_footer = true,
            "--break-lines" => break_lines = true,
            "--cell-values" => cell_values = true,
            "--outline" => outline = true,
            "--tabs" => tabs = true,
            "--comments" => comments = true,
            "--links" => links = true,
            "--names" => names = true,
            "--dimension" => dimension = true,
            "--charts" => charts = true,
            "--hidden" => hidden = true,
            "--theme" => theme = true,
            "--align-horizontal" => match p.value("--align-horizontal") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, value))
                        if !cell.is_empty()
                            && ["left", "center", "right", "general", "justify", "fill"]
                                .contains(&value) =>
                    {
                        align_specs.push(csvx_core::xlsx::CellAlignmentSpec {
                            cell: cell.to_ascii_uppercase(),
                            horizontal: Some(value.to_string()),
                            vertical: None,
                            wrap: false,
                        })
                    }
                    _ => {
                        eprintln!("error: --align-horizontal needs CELL=left|center|right|general|justify|fill");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--align-vertical" => match p.value("--align-vertical") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, value))
                        if !cell.is_empty()
                            && ["top", "center", "bottom", "justify", "distributed"]
                                .contains(&value) =>
                    {
                        align_specs.push(csvx_core::xlsx::CellAlignmentSpec {
                            cell: cell.to_ascii_uppercase(),
                            horizontal: None,
                            vertical: Some(value.to_string()),
                            wrap: false,
                        })
                    }
                    _ => {
                        eprintln!("error: --align-vertical needs CELL=top|center|bottom|justify|distributed");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--wrap-text" => match p.value("--wrap-text") {
                Ok(v) if !v.is_empty() => align_specs.push(csvx_core::xlsx::CellAlignmentSpec {
                    cell: v.to_ascii_uppercase(),
                    horizontal: None,
                    vertical: None,
                    wrap: true,
                }),
                _ => {
                    eprintln!("error: --wrap-text needs a cell reference");
                    return 2;
                }
            },
            "--auto-filter" => match p.value("--auto-filter") {
                Ok(v) => auto_filter = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--cell-font" => match p.value("--cell-font") {
                Ok(v) => match v.split_once('=') {
                    Some((cells, name)) if !cells.trim().is_empty() && !name.trim().is_empty() => {
                        cell_fonts.push((expand_cell_tokens(cells), name.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --cell-font needs CELLS=NAME like \"A2=Arial\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--cell-format" => match p.value("--cell-format") {
                Ok(v) => match v.split_once('=') {
                    Some((cells, code)) if !cells.trim().is_empty() && !code.trim().is_empty() => {
                        number_formats.push((expand_cell_tokens(cells), code.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --cell-format needs CELLS=CODE like \"A2=0.00\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--insert-row" => match p.value("--insert-row") {
                Ok(v) => match v.trim().parse::<u64>() {
                    Ok(row) => insert_rows.push(row),
                    Err(_) => {
                        eprintln!("error: --insert-row needs a row number");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--delete-column" => match p.value("--delete-column") {
                Ok(v) => match v.trim().parse::<u32>() {
                    Ok(column) => delete_columns.push(column),
                    Err(_) => {
                        eprintln!("error: --delete-column needs a column number");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--delete-rows" => match p.value("--delete-rows") {
                Ok(v) => {
                    for part in v.split(',') {
                        let Ok(row) = part.trim().parse::<u64>() else {
                            eprintln!("error: --delete-rows needs comma-separated row numbers");
                            return 2;
                        };
                        delete_rows.push(row);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--set-cell" => match p.value("--set-cell") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, value)) if !cell.trim().is_empty() => {
                        set_cells.push((cell.trim().to_ascii_uppercase(), value.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --set-cell needs CELL=VALUE");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--insert-column" => match p.value("--insert-column") {
                Ok(v) => match v.trim().parse::<u32>() {
                    Ok(column) => insert_columns.push(column),
                    Err(_) => {
                        eprintln!("error: --insert-column needs a column number");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--add-sheet" => match p.value("--add-sheet") {
                Ok(v) if !v.trim().is_empty() => add_sheets.push(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --add-sheet needs a sheet name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sheet-format" => read_sheet_format = true,
            "--clear-sheet-format" => clear_sheet_format = true,
            "--default-row-height" => match p.value("--default-row-height") {
                Ok(v) => match v.trim().parse::<f64>() {
                    Ok(height) if height.is_finite() && (0.0..=409.0).contains(&height) => {
                        default_row_height = Some(height)
                    }
                    _ => {
                        eprintln!("error: --default-row-height needs 0-409");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--default-col-width" => match p.value("--default-col-width") {
                Ok(v) => match v.trim().parse::<f64>() {
                    Ok(width) if width.is_finite() && (0.0..=255.0).contains(&width) => {
                        default_col_width = Some(width)
                    }
                    _ => {
                        eprintln!("error: --default-col-width needs 0-255");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--custom-prop-date" => match p.value("--custom-prop-date") {
                Ok(v) => match v.split_once('=') {
                    Some((name, value)) if !name.trim().is_empty() && !value.trim().is_empty() => {
                        custom_prop_dates.push((name.trim().to_string(), value.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --custom-prop-date needs NAME=ISO8601");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--custom-prop-bool" => match p.value("--custom-prop-bool") {
                Ok(v) => match v.split_once('=') {
                    Some((name, value))
                        if !name.trim().is_empty()
                            && matches!(
                                value.trim().to_ascii_lowercase().as_str(),
                                "true" | "1" | "false" | "0"
                            ) =>
                    {
                        let flag =
                            matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1");
                        custom_prop_bools.push((name.trim().to_string(), flag))
                    }
                    _ => {
                        eprintln!("error: --custom-prop-bool needs NAME=true|false");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--custom-prop-num" => match p.value("--custom-prop-num") {
                Ok(v) => match v.split_once('=') {
                    Some((name, value)) if !name.trim().is_empty() => {
                        match value.trim().parse::<f64>() {
                            Ok(number) if number.is_finite() => {
                                custom_prop_numbers.push((name.trim().to_string(), number))
                            }
                            _ => {
                                eprintln!("error: --custom-prop-num needs NAME=NUMBER");
                                return 2;
                            }
                        }
                    }
                    _ => {
                        eprintln!("error: --custom-prop-num needs NAME=NUMBER");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--custom-prop" => match p.value("--custom-prop") {
                Ok(v) => match v.split_once('=') {
                    Some((name, value)) if !name.trim().is_empty() => {
                        custom_props.push((name.trim().to_string(), value.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --custom-prop needs NAME=VALUE");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--hide-rows" => match p.value("--hide-rows") {
                Ok(v) => {
                    for part in v.split(',') {
                        let Ok(row) = part.trim().parse::<u64>() else {
                            eprintln!("error: --hide-rows needs comma-separated row numbers");
                            return 2;
                        };
                        batch_hide_rows.push(row);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--row-heights" => match p.value("--row-heights") {
                Ok(v) => {
                    for part in v.split(',') {
                        let Some((row, height)) = part.split_once('=') else {
                            eprintln!("error: --row-heights needs ROW=HEIGHT pairs like \"2=30\"");
                            return 2;
                        };
                        let (Ok(row), Ok(height)) =
                            (row.trim().parse::<u64>(), height.trim().parse::<f64>())
                        else {
                            eprintln!("error: --row-heights needs numeric ROW=HEIGHT pairs");
                            return 2;
                        };
                        set_row_heights.push((row, height));
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--replace-image" => match p.value("--replace-image") {
                Ok(v) => match v.split_once('=') {
                    Some((name, src)) if !name.trim().is_empty() && !src.trim().is_empty() => {
                        replace_image = Some((name.trim().to_string(), src.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --replace-image needs NAME=PATH");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--image-alt" => match p.value("--image-alt") {
                Ok(v) => match v.split_once('=') {
                    Some((name, text)) if !name.trim().is_empty() && !text.trim().is_empty() => {
                        image_alt = Some((name.trim().to_string(), text.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --image-alt needs NAME=TEXT");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--top-left" => match p.value("--top-left") {
                Ok(v) if !v.trim().is_empty() => top_left = Some(v.trim().to_ascii_uppercase()),
                Ok(_) => {
                    eprintln!("error: --top-left needs a cell reference");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-formula" => match p.value("--clear-formula") {
                Ok(v) if !v.trim().is_empty() => {
                    clear_formula = Some(v.trim().to_ascii_uppercase())
                }
                Ok(_) => {
                    eprintln!("error: --clear-formula needs a cell reference");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--set-formula" => match p.value("--set-formula") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, formula))
                        if !cell.trim().is_empty() && !formula.trim().is_empty() =>
                    {
                        set_formula =
                            Some((cell.trim().to_ascii_uppercase(), formula.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --set-formula needs CELL=FORMULA like \"A2=SUM(A1:A2)\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-alpha" => match p.value("--chart-label-alpha") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, percent))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && percent.trim().parse::<u8>().is_ok()
                                && (1..=100)
                                    .contains(&percent.trim().parse::<u8>().unwrap_or(0)) =>
                        {
                            chart_label_alphas.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                percent.trim().parse::<u8>().unwrap_or(100),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-alpha needs NAME=SERIES:PERCENT(1-100) like \"Chart 1=1:40\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-alpha needs NAME=SERIES:PERCENT(1-100) like \"Chart 1=1:40\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-text-alpha" => match p.value("--chart-label-text-alpha") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, percent))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && percent.trim().parse::<u8>().is_ok()
                                && percent.trim().parse::<u8>().unwrap_or(101) <= 100 =>
                        {
                            chart_label_text_alphas.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                percent.trim().parse::<u8>().unwrap_or(0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-text-alpha needs NAME=SERIES:PERCENT(0-100) like \"Chart 1=1:60\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-text-alpha needs NAME=SERIES:PERCENT(0-100) like \"Chart 1=1:60\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-italic" => match p.value("--chart-label-italic") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_italics.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-italic needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-italic needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-bold" => match p.value("--chart-label-bold") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_bolds.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-bold needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-bold needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-baseline" => match p.value("--chart-label-baseline") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, percent))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && percent.trim().parse::<i16>().is_ok()
                                && (-100..=100)
                                    .contains(&percent.trim().parse::<i16>().unwrap_or(999)) =>
                        {
                            chart_label_baselines.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                percent.trim().parse::<i16>().unwrap_or(0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-baseline needs NAME=SERIES:PERCENT(-100..100) like \"Chart 1=1:30\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-baseline needs NAME=SERIES:PERCENT(-100..100) like \"Chart 1=1:30\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-strike" => match p.value("--chart-label-strike") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_strikes.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-strike needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-strike needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-underline" => match p.value("--chart-label-underline") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_underlines.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-underline needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-underline needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-char-spacing" => match p.value("--chart-label-char-spacing") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, points))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && points.trim().parse::<f64>().is_ok()
                                && (-10.0..=10.0)
                                    .contains(&points.trim().parse::<f64>().unwrap_or(99.0)) =>
                        {
                            chart_label_char_spacings.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                points.trim().parse::<f64>().unwrap_or(0.0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-char-spacing needs NAME=SERIES:POINTS like \"Chart 1=1:2.5\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-char-spacing needs NAME=SERIES:POINTS like \"Chart 1=1:2.5\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-spacing" => match p.value("--chart-label-spacing") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, percent))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && percent.trim().parse::<u16>().is_ok()
                                && (50..=300)
                                    .contains(&percent.trim().parse::<u16>().unwrap_or(0)) =>
                        {
                            chart_label_spacings.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                percent.trim().parse::<u16>().unwrap_or(100),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-spacing needs NAME=SERIES:PERCENT(50-300) like \"Chart 1=1:150\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-spacing needs NAME=SERIES:PERCENT(50-300) like \"Chart 1=1:150\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-align" => match p.value("--chart-label-align") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, align))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    align.trim().to_ascii_lowercase().as_str(),
                                    "left" | "center" | "right" | "justify"
                                ) =>
                        {
                            chart_label_aligns.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                align.trim().to_ascii_lowercase(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-align needs NAME=SERIES:LEFT/CENTER/RIGHT/JUSTIFY like \"Chart 1=1:right\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-align needs NAME=SERIES:LEFT/CENTER/RIGHT/JUSTIFY like \"Chart 1=1:right\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-anchor" => match p.value("--chart-label-anchor") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, anchor))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    anchor.trim().to_ascii_lowercase().as_str(),
                                    "top" | "center" | "bottom"
                                ) =>
                        {
                            chart_label_anchors.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                anchor.trim().to_ascii_lowercase(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-anchor needs NAME=SERIES:TOP/CENTER/BOTTOM like \"Chart 1=1:bottom\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-anchor needs NAME=SERIES:TOP/CENTER/BOTTOM like \"Chart 1=1:bottom\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-wrap" => match p.value("--chart-label-wrap") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_wraps.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-wrap needs NAME=SERIES:ON/OFF like \"Chart 1=1:off\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-wrap needs NAME=SERIES:ON/OFF like \"Chart 1=1:off\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-rotation" => match p.value("--chart-label-rotation") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, degrees))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && degrees.trim().parse::<f64>().is_ok()
                                && (-180.0..=180.0)
                                    .contains(&degrees.trim().parse::<f64>().unwrap_or(999.0)) =>
                        {
                            chart_label_rotations.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                degrees.trim().parse::<f64>().unwrap_or(0.0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-rotation needs NAME=SERIES:DEGREES like \"Chart 1=1:45\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-rotation needs NAME=SERIES:DEGREES like \"Chart 1=1:45\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-dash" => match p.value("--chart-label-dash") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, dash))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    dash.trim().to_ascii_lowercase().as_str(),
                                    "solid"
                                        | "dash"
                                        | "dot"
                                        | "dashdot"
                                        | "longdash"
                                        | "longdashdot"
                                        | "sysdash"
                                        | "sysdot"
                                ) =>
                        {
                            chart_label_dashes.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                dash.trim().to_ascii_lowercase(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-dash needs NAME=SERIES:STYLE like \"Chart 1=1:dash\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-dash needs NAME=SERIES:STYLE like \"Chart 1=1:dash\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-width" => match p.value("--chart-label-width") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, width))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && width.trim().parse::<f64>().is_ok()
                                && (0.25..=6.0)
                                    .contains(&width.trim().parse::<f64>().unwrap_or(0.0)) =>
                        {
                            chart_label_widths.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                width.trim().parse::<f64>().unwrap_or(1.0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-width needs NAME=SERIES:POINTS like \"Chart 1=1:2.25\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-width needs NAME=SERIES:POINTS like \"Chart 1=1:2.25\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-fill" => match p.value("--chart-label-fill") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, rgb))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && {
                                    let clean = rgb.trim().trim_start_matches('#').to_string();
                                    clean.len() == 6 && clean.chars().all(|c| c.is_ascii_hexdigit())
                                } =>
                        {
                            chart_label_fills.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                rgb.trim().trim_start_matches('#').to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-fill needs NAME=SERIES:RRGGBB like \"Chart 1=1:AABBCC\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-fill needs NAME=SERIES:RRGGBB like \"Chart 1=1:AABBCC\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-border" => match p.value("--chart-label-border") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, rgb))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && {
                                    let clean = rgb.trim().trim_start_matches('#').to_string();
                                    clean.len() == 6 && clean.chars().all(|c| c.is_ascii_hexdigit())
                                } =>
                        {
                            chart_label_borders.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                rgb.trim().trim_start_matches('#').to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-border needs NAME=SERIES:RRGGBB like \"Chart 1=1:112233\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-border needs NAME=SERIES:RRGGBB like \"Chart 1=1:112233\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-size" => match p.value("--chart-label-size") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, size))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && size.trim().parse::<f64>().is_ok()
                                && (1.0..=400.0)
                                    .contains(&size.trim().parse::<f64>().unwrap_or(0.0)) =>
                        {
                            chart_label_sizes.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                size.trim().parse::<f64>().unwrap_or(9.0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-size needs NAME=SERIES:POINTS like \"Chart 1=1:9.5\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-size needs NAME=SERIES:POINTS like \"Chart 1=1:9.5\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-font" => match p.value("--chart-label-font") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, font))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && !font.trim().is_empty() =>
                        {
                            chart_label_fonts.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                font.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-font needs NAME=SERIES:FONT like \"Chart 1=1:Arial\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-font needs NAME=SERIES:FONT like \"Chart 1=1:Arial\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-value" => match p.value("--chart-label-value") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_values.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-value needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-value needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-bubble" => match p.value("--chart-label-bubble") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_bubbles.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-bubble needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-bubble needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-percent" => match p.value("--chart-label-percent") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_percents.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-percent needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-percent needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-category-name" => match p.value("--chart-label-category-name") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_category_names.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-category-name needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-category-name needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-series-name" => match p.value("--chart-label-series-name") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_series_names.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-series-name needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-series-name needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-legend-key" => match p.value("--chart-label-legend-key") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_legend_keys.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-legend-key needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-legend-key needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-leaders" => match p.value("--chart-label-leaders") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, flag))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    flag.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            chart_label_leaders.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                matches!(flag.trim().to_ascii_lowercase().as_str(), "on" | "true"),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-leaders needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-leaders needs NAME=SERIES:ON/OFF like \"Chart 1=1:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-title-border" => match p.value("--chart-title-border") {
                Ok(v) => match v.split_once('=') {
                    Some((name, rgb)) if !name.trim().is_empty() && !rgb.trim().is_empty() => {
                        chart_title_borders.push((name.trim().to_string(), rgb.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-title-border needs NAME=RRGGBB like \"Chart 1=FF8800\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-separator" => match p.value("--chart-label-separator") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, separator))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && !separator.is_empty() =>
                        {
                            chart_label_separators.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                separator.to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-separator needs NAME=SERIES:SEP like \"Chart 1=1:; \"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-separator needs NAME=SERIES:SEP like \"Chart 1=1:; \"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-title-font" => match p.value("--chart-title-font") {
                Ok(v) => match v.split_once('=') {
                    Some((name, font)) if !name.trim().is_empty() && !font.trim().is_empty() => {
                        chart_title_fonts.push((name.trim().to_string(), font.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-title-font needs NAME=FONT like \"Chart 1=Calibri\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-title-size" => match p.value("--chart-title-size") {
                Ok(v) => match v.split_once('=') {
                    Some((name, points))
                        if !name.trim().is_empty() && points.trim().parse::<f64>().is_ok() =>
                    {
                        chart_title_sizes.push((
                            name.trim().to_string(),
                            points.trim().parse::<f64>().unwrap_or(0.0),
                        ))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-title-size needs NAME=POINTS like \"Chart 1=14\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-legend-font" => match p.value("--chart-legend-font") {
                Ok(v) => match v.split_once('=') {
                    Some((name, font)) if !name.trim().is_empty() && !font.trim().is_empty() => {
                        chart_legend_fonts.push((name.trim().to_string(), font.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-legend-font needs NAME=FONT like \"Chart 1=Arial\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-legend-size" => {
                match p.value("--chart-legend-size") {
                    Ok(v) => match v.split_once('=') {
                        Some((name, points))
                            if !name.trim().is_empty() && points.trim().parse::<f64>().is_ok() =>
                        {
                            chart_legend_sizes.push((
                                name.trim().to_string(),
                                points.trim().parse::<f64>().unwrap_or(0.0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-legend-size needs NAME=POINTS like \"Chart 1=11.4\"");
                            return 2;
                        }
                    },
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--chart-label-format" => match p.value("--chart-label-format") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, code))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && !code.trim().is_empty() =>
                        {
                            chart_label_formats.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                code.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-format needs NAME=SERIES:CODE like \"Chart 1=1:0.00\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-format needs NAME=SERIES:CODE like \"Chart 1=1:0.00\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-axis-color" => match p.value("--chart-axis-color") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((axis, rgb))
                            if !name.trim().is_empty()
                                && matches!(
                                    axis.trim().to_ascii_lowercase().as_str(),
                                    "x" | "y"
                                )
                                && !rgb.trim().is_empty() =>
                        {
                            chart_axis_colors.push((
                                name.trim().to_string(),
                                axis.trim().to_string(),
                                rgb.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-axis-color needs NAME=AXIS:RRGGBB like \"Chart 1=y:222222\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-axis-color needs NAME=AXIS:RRGGBB like \"Chart 1=y:222222\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-title-color" => match p.value("--chart-title-color") {
                Ok(v) => match v.split_once('=') {
                    Some((name, rgb)) if !name.trim().is_empty() && !rgb.trim().is_empty() => {
                        chart_title_colors.push((name.trim().to_string(), rgb.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-title-color needs NAME=RRGGBB like \"Chart 1=102030\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-legend-color" => match p.value("--chart-legend-color") {
                Ok(v) => match v.split_once('=') {
                    Some((name, rgb)) if !name.trim().is_empty() && !rgb.trim().is_empty() => {
                        chart_legend_colors.push((name.trim().to_string(), rgb.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-legend-color needs NAME=RRGGBB like \"Chart 1=654321\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--check-text-edge" => match p.value("--check-text-edge") {
                Ok(v) => match v.split_once('=') {
                    Some((range, spec)) => {
                        let parts: Vec<&str> = spec.split(':').collect();
                        if !range.trim().is_empty()
                            && parts.len() == 3
                            && !parts[0].trim().is_empty()
                            && !parts[1].trim().is_empty()
                            && !parts[2].trim().is_empty()
                        {
                            check_text_edges.push((
                                range.trim().to_string(),
                                parts[0].trim().to_string(),
                                parts[1].trim().to_string(),
                                parts[2].trim().to_string(),
                            ))
                        } else {
                            eprintln!("error: --check-text-edge needs RANGE=MODE:TEXT:COLOR like \"A2:A3=begins:urg:1122AA\"");
                            return 2;
                        }
                    }
                    None => {
                        eprintln!("error: --check-text-edge needs RANGE=MODE:TEXT:COLOR like \"A2:A3=begins:urg:1122AA\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-area-border" => match p.value("--chart-area-border") {
                Ok(v) => match v.split_once('=') {
                    Some((name, rgb)) if !name.trim().is_empty() && !rgb.trim().is_empty() => {
                        chart_area_borders.push((name.trim().to_string(), rgb.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-area-border needs NAME=RRGGBB like \"Chart 1=123456\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-error-bars" => match p.value("--chart-error-bars") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, amount))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && amount.trim().parse::<f64>().is_ok() =>
                        {
                            chart_error_bars.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                amount.trim().parse::<f64>().unwrap_or(0.0),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-error-bars needs NAME=SERIES:AMOUNT like \"Chart 1=1:2.5\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-error-bars needs NAME=SERIES:AMOUNT like \"Chart 1=1:2.5\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-plot-border" => match p.value("--chart-plot-border") {
                Ok(v) => match v.split_once('=') {
                    Some((name, rgb)) if !name.trim().is_empty() && !rgb.trim().is_empty() => {
                        chart_plot_borders.push((name.trim().to_string(), rgb.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-plot-border needs NAME=RRGGBB like \"Chart 1=FF0000\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-color" => match p.value("--chart-label-color") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, rgb))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && !rgb.trim().is_empty() =>
                        {
                            chart_label_colors.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                rgb.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-color needs NAME=SERIES:RRGGBB like \"Chart 1=1:112233\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-color needs NAME=SERIES:RRGGBB like \"Chart 1=1:112233\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-grid-dash" => {
                match p.value("--chart-grid-dash") {
                    Ok(v) => match v.split_once('=') {
                        Some((name, spec)) => match spec.split_once(':') {
                            Some((axis, dash))
                                if !name.trim().is_empty()
                                    && matches!(
                                        axis.trim().to_ascii_lowercase().as_str(),
                                        "x" | "y"
                                    )
                                    && matches!(
                                        dash.trim().to_ascii_lowercase().as_str(),
                                        "solid"
                                            | "dash"
                                            | "dot"
                                            | "dashdot"
                                            | "dash-dot"
                                            | "longdash"
                                            | "long-dash"
                                    ) =>
                            {
                                chart_grid_dashes.push((
                                    name.trim().to_string(),
                                    axis.trim().to_string(),
                                    dash.trim().to_string(),
                                ))
                            }
                            _ => {
                                eprintln!("error: --chart-grid-dash needs NAME=AXIS:DASH like \"Chart 1=y:dash\"");
                                return 2;
                            }
                        },
                        None => {
                            eprintln!("error: --chart-grid-dash needs NAME=AXIS:DASH like \"Chart 1=y:dash\"");
                            return 2;
                        }
                    },
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--chart-grid-color" => match p.value("--chart-grid-color") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((axis, rgb))
                            if !name.trim().is_empty()
                                && matches!(
                                    axis.trim().to_ascii_lowercase().as_str(),
                                    "x" | "y"
                                )
                                && !rgb.trim().is_empty() =>
                        {
                            chart_grid_colors.push((
                                name.trim().to_string(),
                                axis.trim().to_string(),
                                rgb.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-grid-color needs NAME=AXIS:RRGGBB like \"Chart 1=y:FF0000\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-grid-color needs NAME=AXIS:RRGGBB like \"Chart 1=y:FF0000\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-crosses" => {
                match p.value("--chart-crosses") {
                    Ok(v) => match v.split_once('=') {
                        Some((name, spec)) => match spec.split_once(':') {
                            Some((axis, value))
                                if !name.trim().is_empty()
                                    && matches!(
                                        axis.trim().to_ascii_lowercase().as_str(),
                                        "x" | "y"
                                    )
                                    && matches!(
                                        value.trim().to_ascii_lowercase().as_str(),
                                        "auto" | "autozero" | "min" | "max"
                                    ) =>
                            {
                                chart_crosses.push((
                                    name.trim().to_string(),
                                    axis.trim().to_string(),
                                    value.trim().to_string(),
                                ))
                            }
                            _ => {
                                eprintln!("error: --chart-crosses needs NAME=AXIS:VALUE like \"Chart 1=x:max\"");
                                return 2;
                            }
                        },
                        None => {
                            eprintln!("error: --chart-crosses needs NAME=AXIS:VALUE like \"Chart 1=x:max\"");
                            return 2;
                        }
                    },
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--clear-breaks" => clear_breaks = true,
            "--clear-sparklines" => clear_sparklines = true,
            "--list-sparklines" => list_sparklines = true,
            "--list-sparklines-json" => list_sparklines_json = true,
            "--show-sparkline-options" => show_sparkline_options = true,
            "--list-conditional-formats" => list_conditional_formats = true,
            "--list-conditional-formats-json" => list_conditional_formats_json = true,
            "--list-data-validations" => list_data_validations = true,
            "--list-data-validations-json" => list_data_validations_json = true,
            "--list-hyperlinks" => list_hyperlinks = true,
            "--list-hyperlinks-json" => list_hyperlinks_json = true,
            "--rename-defined-name" => match p.value("--rename-defined-name") {
                Ok(v) => match v.split_once('=') {
                    Some((from, to)) if !from.trim().is_empty() && !to.trim().is_empty() => {
                        rename_defined_names.push((from.trim().to_string(), to.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --rename-defined-name needs OLD=NEW");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--defined-name-scope" => match p.value("--defined-name-scope") {
                Ok(v) if !v.trim().is_empty() => defined_name_scope = Some(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --defined-name-scope needs a sheet name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--set-comment-text" => match p.value("--set-comment-text") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, text)) if !cell.trim().is_empty() && !text.trim().is_empty() => {
                        comment_texts
                            .push((cell.trim().to_ascii_uppercase(), text.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --set-comment-text needs CELL=TEXT");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--retarget-link" => match p.value("--retarget-link") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, target))
                        if !cell.trim().is_empty() && !target.trim().is_empty() =>
                    {
                        retarget_links
                            .push((cell.trim().to_ascii_uppercase(), target.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --retarget-link needs CELL=URL");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--add-defined-name" => match p.value("--add-defined-name") {
                Ok(v) => match v.split_once('=') {
                    Some((name, value)) if !name.trim().is_empty() && !value.trim().is_empty() => {
                        add_defined_names.push((name.trim().to_string(), value.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --add-defined-name needs NAME=VALUE like \"rate=data!A1\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-defined-name" => match p.value("--remove-defined-name") {
                Ok(v) if !v.trim().is_empty() => remove_defined_names.push(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --remove-defined-name needs a name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-tab-colors" => clear_tab_colors = true,
            "--remove-tab-color" => match p.value("--remove-tab-color") {
                Ok(v) if !v.trim().is_empty() => remove_tab_colors.push(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --remove-tab-color needs a sheet name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-defined-names" => clear_defined_names = true,
            "--clear-protection-password" => clear_protection_password = true,
            "--workbook-protection" => workbook_protection = true,
            "--clear-workbook-protection" => clear_workbook_protection = true,
            "--custom-props" => read_custom_props = true,
            "--remove-custom-prop" => match p.value("--remove-custom-prop") {
                Ok(v) if !v.trim().is_empty() => remove_custom_prop = Some(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --remove-custom-prop needs a property name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--set-workbook-protection" => match p.value("--set-workbook-protection") {
                Ok(v) if !v.trim().is_empty() => {
                    set_workbook_protection = v
                        .split(',')
                        .map(|lock| lock.trim().to_string())
                        .filter(|lock| !lock.is_empty())
                        .collect()
                }
                Ok(_) => {
                    eprintln!("error: --set-workbook-protection needs lockStructure,lockWindows");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--workbook-password-hash" => match p.value("--workbook-password-hash") {
                Ok(v) if !v.trim().is_empty() => {
                    workbook_password_hash = Some(v.trim().to_string())
                }
                Ok(_) => {
                    eprintln!("error: --workbook-password-hash needs 4 hex digits");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--set-protection-hash" => match p.value("--set-protection-hash") {
                Ok(v) if !v.trim().is_empty() => set_protection_hash = Some(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --set-protection-hash needs a 4 hex digit hash");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--protect-unlock-actions" => match p.value("--protect-unlock-actions") {
                Ok(v) if !v.trim().is_empty() => {
                    protect_unlock_actions = v
                        .split(',')
                        .map(|action| action.trim().to_string())
                        .filter(|action| !action.is_empty())
                        .collect()
                }
                Ok(_) => {
                    eprintln!("error: --protect-unlock-actions needs sort,autoFilter,...");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--protect-lock-actions" => match p.value("--protect-lock-actions") {
                Ok(v) if !v.trim().is_empty() => {
                    protect_lock_actions = v
                        .split(',')
                        .map(|action| action.trim().to_string())
                        .filter(|action| !action.is_empty())
                        .collect()
                }
                Ok(_) => {
                    eprintln!("error: --protect-lock-actions needs formatCells,sort,...");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-page-margins" => clear_page_margins = true,
            "--list-tab-colors" => list_tab_colors = true,
            "--list-tables" => list_tables = true,
            "--list-tables-json" => list_tables_json = true,
            "--list-images" => list_images = true,
            "--list-images-json" => list_images_json = true,
            "--list-charts" => list_charts = true,
            "--list-charts-json" => list_charts_json = true,
            "--list-pivots" => list_pivots = true,
            "--list-merges" => list_merges = true,
            "--show-print-layout" => show_print_layout = true,
            "--show-core-props" => show_core_props = true,
            "--list-sheet-visibility" => list_sheet_visibility = true,
            "--list-page-breaks" => list_page_breaks = true,
            "--list-page-breaks-json" => list_page_breaks_json = true,
            "--list-pivot-caches" => list_pivot_caches = true,
            "--clear-data-validations" => clear_data_validations = true,
            "--clear-all-conditional-formats" => clear_all_conditional_formats = true,
            "--clear-outlines" => clear_outlines = true,
            "--clear-hyperlinks" => clear_hyperlinks = true,
            "--clear-comments" => clear_comments = true,
            "--set-comment-author" => match p.value("--set-comment-author") {
                Ok(v) if !v.trim().is_empty() => {
                    rewrite_comment_author = Some(v.trim().to_string())
                }
                Ok(_) => {
                    eprintln!("error: --set-comment-author needs an author name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--row-outline" => match p.value("--row-outline") {
                Ok(v) => {
                    let parts: Vec<&str> = v.split(':').collect();
                    let parsed = match parts.as_slice() {
                        [index, level] => Some((index.trim().to_string(), level.trim(), false)),
                        [index, level, flag] => Some((
                            index.trim().to_string(),
                            level.trim(),
                            flag.trim() == "hidden",
                        )),
                        _ => None,
                    };
                    match parsed.and_then(|(index, level, hidden)| {
                        Some((index, level.parse::<u32>().ok()?, hidden))
                    }) {
                        Some((index, level, hidden)) if (1..=7).contains(&level) => {
                            row_outlines.push((index, level, hidden))
                        }
                        _ => {
                            eprintln!("error: --row-outline needs INDEX:LEVEL[:hidden]");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--col-outline" => match p.value("--col-outline") {
                Ok(v) => {
                    let parts: Vec<&str> = v.split(':').collect();
                    let parsed = match parts.as_slice() {
                        [index, level] => Some((index.trim().to_string(), level.trim(), false)),
                        [index, level, flag] => Some((
                            index.trim().to_string(),
                            level.trim(),
                            flag.trim() == "hidden",
                        )),
                        _ => None,
                    };
                    match parsed.and_then(|(index, level, hidden)| {
                        Some((index, level.parse::<u32>().ok()?, hidden))
                    }) {
                        Some((index, level, hidden)) if (1..=7).contains(&level) => {
                            col_outlines.push((index, level, hidden))
                        }
                        _ => {
                            eprintln!("error: --col-outline needs INDEX:LEVEL[:hidden]");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--show-outline" => show_outline = true,
            "--set-sheet-visibility" => match p.value("--set-sheet-visibility") {
                Ok(v) => match v.rsplit_once(':') {
                    Some((sheet, state))
                        if !sheet.trim().is_empty()
                            && matches!(state.trim(), "visible" | "hidden" | "veryHidden") =>
                    {
                        sheet_states.push((sheet.trim().to_string(), state.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --set-sheet-visibility needs SHEET:visible|hidden|veryHidden"
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-pivot" => match p.value("--remove-pivot") {
                Ok(v) if !v.trim().is_empty() => remove_pivots.push(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --remove-pivot needs a pivot table name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--table-stripes" => match p.value("--table-stripes") {
                Ok(v) => match v.rsplit_once(':') {
                    Some((table, mode))
                        if !table.trim().is_empty()
                            && matches!(mode.trim(), "rows" | "cols" | "both" | "none") =>
                    {
                        let (row, col) = match mode.trim() {
                            "rows" => (true, false),
                            "cols" => (false, true),
                            "both" => (true, true),
                            _ => (false, false),
                        };
                        table_stripes.push((table.trim().to_string(), row, col))
                    }
                    _ => {
                        eprintln!("error: --table-stripes needs TABLE:rows|cols|both|none");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-table" => match p.value("--remove-table") {
                Ok(v) if !v.trim().is_empty() => remove_tables.push(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --remove-table needs a table name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--table-style" => {
                match p.value("--table-style") {
                    Ok(v) => match v.rsplit_once(':') {
                        Some((table, style))
                            if !table.trim().is_empty() && !style.trim().is_empty() =>
                        {
                            table_styles.push((table.trim().to_string(), style.trim().to_string()))
                        }
                        _ => {
                            eprintln!("error: --table-style needs TABLE:STYLE like Records:TableStyleLight9");
                            return 2;
                        }
                    },
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--remove-conditional-rule" => match p.value("--remove-conditional-rule") {
                Ok(v) => match v.rsplit_once(':') {
                    Some((range, priority))
                        if range.trim().contains(':')
                            && priority.trim().parse::<usize>().is_ok() =>
                    {
                        remove_conditional_rules.push((
                            range.trim().replace('$', ""),
                            priority.trim().parse::<usize>().unwrap_or(0),
                        ))
                    }
                    _ => {
                        eprintln!("error: --remove-conditional-rule needs RANGE:PRIORITY");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-conditional-formats" => match p.value("--clear-conditional-formats") {
                Ok(v) if v.contains(':') => clear_conditional_range = Some(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --clear-conditional-formats needs a range like A2:A3");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--show-cell-format" => match p.value("--show-cell-format") {
                Ok(v) => {
                    let mut value = v.as_str();
                    if let Some((sheet, rest)) = v.split_once(':') {
                        if !sheet.trim().is_empty()
                            && parse_cell_ref(sheet.trim()).is_none()
                            && rest.chars().any(|c| c.is_ascii_alphabetic())
                        {
                            show_cell_format_sheet = Some(sheet.trim().to_string());
                            value = rest;
                        }
                    }
                    let mut cells: Vec<String> = Vec::new();
                    for token in value
                        .split(',')
                        .map(|cell| cell.trim().to_ascii_uppercase())
                    {
                        if token.is_empty() {
                            continue;
                        }
                        match token.split_once(':') {
                            Some((start, end)) => {
                                let (Some(a), Some(b)) =
                                    (parse_cell_ref(start), parse_cell_ref(end))
                                else {
                                    eprintln!(
                                        "error: --show-cell-format needs cells like \"A2\" or \"A1:B3\""
                                    );
                                    return 2;
                                };
                                for row in a.1.min(b.1)..=a.1.max(b.1) {
                                    for col in a.0.min(b.0)..=a.0.max(b.0) {
                                        cells.push(format_cell_ref(col, row));
                                    }
                                }
                            }
                            None => match parse_cell_ref(&token) {
                                Some((col, row)) => cells.push(format_cell_ref(col, row)),
                                None => {
                                    eprintln!(
                                        "error: --show-cell-format needs cells like \"A2\" or \"A1:B3\""
                                    );
                                    return 2;
                                }
                            },
                        }
                    }
                    if cells.is_empty() {
                        eprintln!("error: --show-cell-format needs cells like \"A2,B2\"");
                        return 2;
                    }
                    cells.sort();
                    cells.dedup();
                    show_cell_format = cells;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--show-freeze" => {
                show_freeze = Some(p.value("--show-freeze").ok().map(|v| v.trim().to_string()));
            }
            "--auto-width" => auto_width = true,
            "--auto-row-height" => auto_row_height = true,
            "--select-cell" => match p.value("--select-cell") {
                Ok(v) if !v.trim().is_empty() => select_cell = Some(v.trim().to_ascii_uppercase()),
                Ok(_) => {
                    eprintln!("error: --select-cell needs cells/areas like B5, B5:D9 or A1,B5:D9");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--freeze-cols" => match p.value("--freeze-cols") {
                Ok(v) => match v.trim().parse::<u32>() {
                    Ok(cols) if (1..=16_383).contains(&cols) => freeze_cols = Some(cols),
                    _ => {
                        eprintln!("error: --freeze-cols needs 1-16383");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--freeze-rows" => match p.value("--freeze-rows") {
                Ok(v) => match v.trim().parse::<u32>() {
                    Ok(rows) if (1..1_048_576).contains(&rows) => freeze_rows = Some(rows),
                    _ => {
                        eprintln!("error: --freeze-rows needs 1-1048575");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--freeze-panes" => match p.value("--freeze-panes") {
                Ok(v) => {
                    let parsed = match v.split(':').collect::<Vec<_>>().as_slice() {
                        [x, y, cell] => match (x.trim().parse::<u32>(), y.trim().parse::<u32>()) {
                            (Ok(x), Ok(y)) if !cell.trim().is_empty() => {
                                Some((None, x, y, cell.trim().to_string()))
                            }
                            _ => None,
                        },
                        [sheet, x, y, cell] => {
                            match (x.trim().parse::<u32>(), y.trim().parse::<u32>()) {
                                (Ok(x), Ok(y))
                                    if !cell.trim().is_empty() && !sheet.trim().is_empty() =>
                                {
                                    Some((
                                        Some(sheet.trim().to_string()),
                                        x,
                                        y,
                                        cell.trim().to_string(),
                                    ))
                                }
                                _ => None,
                            }
                        }
                        _ => None,
                    };
                    match parsed {
                        Some(pane) => freeze_panes = Some(pane),
                        None => {
                            eprintln!("error: --freeze-panes needs X:Y:CELL like \"1:1:B2\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-sparkline-options" => clear_sparkline_options = true,
            "--clear-sparkline-colors" => clear_sparkline_colors = true,
            "--sparkline-type" => match p.value("--sparkline-type") {
                Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
                    "line" | "column" => sparkline_kind = Some(v.trim().to_ascii_lowercase()),
                    "win-loss" | "winloss" | "stacked" => {
                        sparkline_kind = Some("win-loss".to_string())
                    }
                    _ => {
                        eprintln!("error: --sparkline-type needs LINE/COLUMN/WIN-LOSS");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-sparkline" => match p.value("--remove-sparkline") {
                Ok(v) => match v.trim().parse::<usize>() {
                    Ok(index) => remove_sparklines.push(index),
                    Err(_) => {
                        eprintln!("error: --remove-sparkline needs an index like \"0\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--retarget-sparkline" => match p.value("--retarget-sparkline") {
                Ok(v) => {
                    let parsed = v.split_once(':').and_then(|(idx, rest)| {
                        let index = idx.trim().parse::<usize>().ok()?;
                        let (source, target) = rest.split_once("=>")?;
                        Some((index, source.trim().to_string(), target.trim().to_string()))
                    });
                    match parsed {
                        Some(entry) => retarget_sparklines.push(entry),
                        None => {
                            eprintln!("error: --retarget-sparkline needs INDEX:SOURCE=>TARGET like \"0:data!B2:C2=>H2\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-x-axis" => match p.value("--sparkline-x-axis") {
                Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "true" => sparkline_x_axis = Some(true),
                    "off" | "false" => sparkline_x_axis = Some(false),
                    _ => {
                        eprintln!("error: --sparkline-x-axis needs ON/OFF");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-axis-types" => {
                match p.value("--sparkline-axis-types") {
                    Ok(v) => {
                        let mut min: Option<String> = None;
                        let mut max: Option<String> = None;
                        let mut ok = true;
                        for part in v.split(',') {
                            let Some((name, kind)) = part.split_once('=') else {
                                ok = false;
                                break;
                            };
                            let kind = kind.trim().to_ascii_lowercase();
                            if kind != "group" && kind != "individual" {
                                ok = false;
                                break;
                            }
                            match name.trim().to_ascii_lowercase().as_str() {
                                "min" => min = Some(kind),
                                "max" => max = Some(kind),
                                _ => {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if ok && (min.is_some() || max.is_some()) {
                            sparkline_axis_types = Some((min, max));
                        } else {
                            eprintln!("error: --sparkline-axis-types needs min=/max= with GROUP/INDIVIDUAL");
                            return 2;
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--sparkline-hidden" => match p.value("--sparkline-hidden") {
                Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "true" => sparkline_hidden = Some(true),
                    "off" | "false" => sparkline_hidden = Some(false),
                    _ => {
                        eprintln!("error: --sparkline-hidden needs ON/OFF");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-axis-range" => match p.value("--sparkline-axis-range") {
                Ok(v) => {
                    let parsed = v.split_once(':').and_then(|(low, high)| {
                        let parse = |text: &str| -> Option<Option<f64>> {
                            let text = text.trim();
                            if text.is_empty() || text == "-" || text.eq_ignore_ascii_case("none") {
                                return Some(None);
                            }
                            text.parse::<f64>().ok().map(Some)
                        };
                        Some((parse(low)?, parse(high)?))
                    });
                    match parsed {
                        Some((low, high)) if low.is_some() || high.is_some() => {
                            sparkline_axis_range = Some((low, high))
                        }
                        _ => {
                            eprintln!("error: --sparkline-axis-range needs MIN:MAX like \"0:10\" or \"0:-\" / \"-:10\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-empty-cells" => match p.value("--sparkline-empty-cells") {
                Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
                    "gap" | "zero" | "span" => {
                        sparkline_empty_cells = Some(v.trim().to_ascii_lowercase())
                    }
                    _ => {
                        eprintln!("error: --sparkline-empty-cells needs GAP/ZERO/SPAN");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-date-axis" => match p.value("--sparkline-date-axis") {
                Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "true" => sparkline_date_axis = Some(true),
                    "off" | "false" => sparkline_date_axis = Some(false),
                    _ => {
                        eprintln!("error: --sparkline-date-axis needs ON/OFF");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-highlight" => match p.value("--sparkline-highlight") {
                Ok(v) => {
                    let mut ok = true;
                    let mut pairs: Vec<(String, bool)> = Vec::new();
                    for part in v.split(',') {
                        match part.split_once('=') {
                            Some((name, state)) => {
                                let name = name.trim().to_ascii_lowercase();
                                let enabled = match state.trim().to_ascii_lowercase().as_str() {
                                    "on" | "true" => true,
                                    "off" | "false" => false,
                                    _ => {
                                        ok = false;
                                        break;
                                    }
                                };
                                if matches!(
                                    name.as_str(),
                                    "high" | "low" | "first" | "last" | "negative"
                                ) {
                                    pairs.push((name, enabled));
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok && !pairs.is_empty() {
                        sparkline_highlights = pairs;
                    } else {
                        eprintln!("error: --sparkline-highlight needs NAME=ON/OFF pairs like \"high=on,negative=on\"");
                        return 2;
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-width" => match p.value("--sparkline-width") {
                Ok(v) => match v.trim().parse::<f64>() {
                    Ok(points) if (0.25..=6.0).contains(&points) => sparkline_width = Some(points),
                    _ => {
                        eprintln!("error: --sparkline-width needs POINTS(0.25-6) like \"1.5\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-markers" => match p.value("--sparkline-markers") {
                Ok(v) => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "true" => sparkline_markers = Some(true),
                    "off" | "false" => sparkline_markers = Some(false),
                    _ => {
                        eprintln!("error: --sparkline-markers needs ON/OFF");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline-color" => match p.value("--sparkline-color") {
                Ok(v) => {
                    let parts: Vec<&str> = v.split(':').collect();
                    let ok = parts.len() == 3
                        && !parts[0].trim().is_empty()
                        && matches!(
                            parts[1].trim().to_ascii_lowercase().as_str(),
                            "series"
                                | "negative"
                                | "axis"
                                | "marker"
                                | "first"
                                | "last"
                                | "high"
                                | "low"
                        )
                        && parts[2].trim().len() == 6
                        && parts[2].trim().chars().all(|c| c.is_ascii_hexdigit());
                    if ok {
                        sparkline_colors.push((
                            parts[0].trim().to_string(),
                            parts[1].trim().to_ascii_lowercase(),
                            parts[2].trim().to_string(),
                        ));
                    } else {
                        eprintln!("error: --sparkline-color needs SHEET:TARGET:HEX like \"one:series:112233\"");
                        return 2;
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--sparkline" => match p.value("--sparkline") {
                Ok(v) => match v.split_once("=>") {
                    Some((source, tail)) => {
                        let parsed = tail
                            .rsplit_once(':')
                            .filter(|(target, kind)| {
                                !target.trim().is_empty()
                                    && matches!(
                                        kind.trim().to_ascii_lowercase().as_str(),
                                        "line" | "column" | "win-loss"
                                    )
                            })
                            .map(|(target, kind)| {
                                (target.trim().to_string(), kind.trim().to_ascii_lowercase())
                            });
                        match parsed {
                            Some((target, kind)) if source.contains('!') => {
                                sparklines.push((None, source.trim().to_string(), target, kind))
                            }
                            _ => {
                                eprintln!("error: --sparkline needs SHEET!RANGE=>TARGET:KIND like \"one!B2:D2=>E2:line\"");
                                return 2;
                            }
                        }
                    }
                    None => {
                        eprintln!("error: --sparkline needs SHEET!RANGE=>TARGET:KIND like \"one!B2:D2=>E2:line\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-point-label" => match p.value("--chart-point-label") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => {
                        let parts: Vec<&str> = spec.split(':').collect();
                        let ok = parts.len() == 3
                            && !name.trim().is_empty()
                            && parts[0].trim().parse::<u32>().is_ok()
                            && parts[1].trim().parse::<u32>().is_ok()
                            && matches!(
                                parts[2].trim().to_ascii_lowercase().as_str(),
                                "on" | "off" | "true" | "false"
                            );
                        if ok {
                            chart_point_labels.push((
                                name.trim().to_string(),
                                parts[0].trim().parse::<u32>().unwrap_or(1),
                                parts[1].trim().parse::<u32>().unwrap_or(1),
                                matches!(
                                    parts[2].trim().to_ascii_lowercase().as_str(),
                                    "on" | "true"
                                ),
                            ));
                        } else {
                            eprintln!("error: --chart-point-label needs NAME=SERIES:POINT:ON/OFF like \"Chart 1=1:2:on\"");
                            return 2;
                        }
                    }
                    None => {
                        eprintln!("error: --chart-point-label needs NAME=SERIES:POINT:ON/OFF like \"Chart 1=1:2:on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-label-pos" => match p.value("--chart-label-pos") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, position))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    position.trim().to_ascii_lowercase().as_str(),
                                    "center"
                                        | "inside-end"
                                        | "inside-base"
                                        | "outside-end"
                                        | "outside-base"
                                        | "best-fit"
                                ) =>
                        {
                            chart_label_positions.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                position.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-label-pos needs NAME=SERIES:POSITION like \"Chart 1=1:outside-end\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-label-pos needs NAME=SERIES:POSITION like \"Chart 1=1:outside-end\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-invert" => match p.value("--chart-invert") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, state))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    state.trim().to_ascii_lowercase().as_str(),
                                    "on" | "off" | "true" | "false"
                                ) =>
                        {
                            let invert =
                                matches!(state.trim().to_ascii_lowercase().as_str(), "on" | "true");
                            chart_inverts.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                invert,
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-invert needs NAME=SERIES:on|off like \"Chart 1=1:on\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!(
                            "error: --chart-invert needs NAME=SERIES:on|off like \"Chart 1=1:on\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--check-text" => match p.value("--check-text") {
                Ok(v) => match v.split_once('=') {
                    Some((range, spec)) => match spec.split_once(':') {
                        Some((text, color))
                            if !range.trim().is_empty()
                                && !text.trim().is_empty()
                                && !color.trim().is_empty() =>
                        {
                            check_texts.push((
                                range.trim().to_string(),
                                text.trim().to_string(),
                                color.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --check-text needs RANGE=TEXT:COLOR like \"A2:A3=urgent:FFAA00\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --check-text needs RANGE=TEXT:COLOR like \"A2:A3=urgent:FFAA00\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--check-above" => match p.value("--check-above") {
                Ok(v) => match v.split_once('=') {
                    Some((range, color))
                        if !range.trim().is_empty() && !color.trim().is_empty() =>
                    {
                        check_aboves.push((range.trim().to_string(), color.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --check-above needs RANGE=COLOR like \"A2:A4=AB12CD\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--check-duplicate" => match p.value("--check-duplicate") {
                Ok(v) => match v.split_once('=') {
                    Some((range, color))
                        if !range.trim().is_empty() && !color.trim().is_empty() =>
                    {
                        check_duplicates.push((range.trim().to_string(), color.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --check-duplicate needs RANGE=COLOR like \"A2:A4=00AA00\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-trendline" => match p.value("--chart-trendline") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, kind))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    kind.trim().to_ascii_lowercase().as_str(),
                                    "linear" | "exp" | "log" | "poly" | "movingavg" | "none"
                                ) =>
                        {
                            chart_trendlines.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                kind.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-trendline needs NAME=SERIES:KIND like \"Chart 1=1:linear\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-trendline needs NAME=SERIES:KIND like \"Chart 1=1:linear\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--check-top" => {
                match p.value("--check-top") {
                    Ok(v) => {
                        match v.split_once('=') {
                            Some((range, spec)) => match spec.split_once(':') {
                                Some((rank, color))
                                    if !range.trim().is_empty()
                                        && rank.trim().parse::<u32>().is_ok()
                                        && !color.trim().is_empty() =>
                                {
                                    check_tops.push((
                                        range.trim().to_string(),
                                        rank.trim().parse::<u32>().unwrap_or(0),
                                        color.trim().to_string(),
                                    ))
                                }
                                _ => {
                                    eprintln!("error: --check-top needs RANGE=RANK:COLOR like \"A2:A4=3:FF0000\"");
                                    return 2;
                                }
                            },
                            None => {
                                eprintln!("error: --check-top needs RANGE=RANK:COLOR like \"A2:A4=3:FF0000\"");
                                return 2;
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--chart-marker" => match p.value("--chart-marker") {
                Ok(v) => match v.split_once('=') {
                    Some((name, spec)) => match spec.split_once(':') {
                        Some((series, symbol))
                            if !name.trim().is_empty()
                                && series.trim().parse::<u32>().is_ok()
                                && matches!(
                                    symbol.trim().to_ascii_lowercase().as_str(),
                                    "circle" | "square" | "diamond" | "triangle" | "none"
                                ) =>
                        {
                            chart_markers.push((
                                name.trim().to_string(),
                                series.trim().parse::<u32>().unwrap_or(1),
                                symbol.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-marker needs NAME=SERIES:SYMBOL like \"Chart 1=1:circle\"");
                            return 2;
                        }
                    },
                    None => {
                        eprintln!("error: --chart-marker needs NAME=SERIES:SYMBOL like \"Chart 1=1:circle\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--check-icon" => match p.value("--check-icon") {
                Ok(v) => match v.split_once('=') {
                    Some((range, icon)) if !range.trim().is_empty() && !icon.trim().is_empty() => {
                        check_icons.push((range.trim().to_string(), icon.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --check-icon needs RANGE=ICONSET like \"A2:A3=3TrafficLights1\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-line-width" => match p.value("--chart-line-width") {
                Ok(v) => match v.split_once('=') {
                    Some((name, width))
                        if !name.trim().is_empty() && width.trim().parse::<u32>().is_ok() =>
                    {
                        let width = width.trim().parse::<u32>().unwrap_or(0);
                        chart_line_widths.push((name.trim().to_string(), width))
                    }
                    _ => {
                        eprintln!("error: --chart-line-width needs NAME=POINTS like \"Chart 1=3\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-smooth" => match p.value("--chart-smooth") {
                Ok(v) => match v.split_once('=') {
                    Some((name, state))
                        if !name.trim().is_empty()
                            && matches!(
                                state.trim().to_ascii_lowercase().as_str(),
                                "on" | "off" | "true" | "false"
                            ) =>
                    {
                        let smooth =
                            matches!(state.trim().to_ascii_lowercase().as_str(), "on" | "true");
                        chart_smooths.push((name.trim().to_string(), smooth))
                    }
                    _ => {
                        eprintln!("error: --chart-smooth needs NAME=on|off like \"Chart 1=on\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-bar-direction" => {
                match p.value("--chart-bar-direction") {
                    Ok(v) => match v.split_once('=') {
                        Some((name, direction))
                            if !name.trim().is_empty()
                                && matches!(
                                    direction.trim().to_ascii_lowercase().as_str(),
                                    "col" | "column" | "vertical" | "bar" | "horizontal"
                                ) =>
                        {
                            chart_bar_directions
                                .push((name.trim().to_string(), direction.trim().to_string()))
                        }
                        _ => {
                            eprintln!("error: --chart-bar-direction needs NAME=col|bar like \"Chart 1=bar\"");
                            return 2;
                        }
                    },
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--chart-plot-color" => match p.value("--chart-plot-color") {
                Ok(v) => match v.split_once('=') {
                    Some((name, rgb)) if !name.trim().is_empty() && !rgb.trim().is_empty() => {
                        chart_plot_colors.push((name.trim().to_string(), rgb.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-plot-color needs NAME=RRGGBB like \"Chart 1=DDEEFF\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-gap-width" => match p.value("--chart-gap-width") {
                Ok(v) => match v.split_once('=') {
                    Some((name, width))
                        if !name.trim().is_empty() && width.trim().parse::<u32>().is_ok() =>
                    {
                        let width = width.trim().parse::<u32>().unwrap_or(0);
                        chart_gap_widths.push((name.trim().to_string(), width))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-gap-width needs NAME=NUMBER like \"Chart 1=150\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-overlap" => match p.value("--chart-overlap") {
                Ok(v) => match v.split_once('=') {
                    Some((name, overlap))
                        if !name.trim().is_empty() && overlap.trim().parse::<i32>().is_ok() =>
                    {
                        chart_overlaps.push((
                            name.trim().to_string(),
                            overlap.trim().parse::<i32>().unwrap_or(0),
                        ))
                    }
                    _ => {
                        eprintln!("error: --chart-overlap needs NAME=NUMBER like \"Chart 1=50\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-axis-visible" => match p.value("--chart-axis-visible") {
                Ok(v) => {
                    let parsed = v
                        .split_once('=')
                        .and_then(|(name, rest)| {
                            rest.split_once(':')
                                .map(|(axis, state)| (name, axis, state))
                        })
                        .and_then(|(name, axis, state)| {
                            let state = state.trim().to_ascii_lowercase();
                            let visible = match state.as_str() {
                                "on" | "true" => true,
                                "off" | "false" => false,
                                _ => return None,
                            };
                            (!name.trim().is_empty() && !axis.trim().is_empty()).then(|| {
                                (name.trim().to_string(), axis.trim().to_string(), visible)
                            })
                        });
                    match parsed {
                        Some(parsed) => chart_axis_visible.push(parsed),
                        None => {
                            eprintln!("error: --chart-axis-visible needs NAME=AXIS:on|off like \"Chart 1=y:off\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-tick-labels" => match p.value("--chart-tick-labels") {
                Ok(v) => {
                    let parsed = v
                        .split_once('=')
                        .and_then(|(name, rest)| {
                            rest.split_once(':')
                                .map(|(axis, position)| (name, axis, position))
                        })
                        .and_then(|(name, axis, position)| {
                            matches!(
                                position.trim().to_ascii_lowercase().as_str(),
                                "high" | "low" | "next-to" | "nextto" | "none"
                            )
                            .then(|| {
                                (
                                    name.trim().to_string(),
                                    axis.trim().to_string(),
                                    position.trim().to_string(),
                                )
                            })
                            .filter(|(name, axis, _)| !name.is_empty() && !axis.is_empty())
                        });
                    match parsed {
                        Some(parsed) => chart_tick_labels.push(parsed),
                        None => {
                            eprintln!("error: --chart-tick-labels needs NAME=AXIS:POSITION like \"Chart 1=y:high\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-gridlines" => match p.value("--chart-gridlines") {
                Ok(v) => {
                    let parsed = v
                        .split_once('=')
                        .and_then(|(name, rest)| {
                            rest.split_once(':')
                                .map(|(axis, state)| (name, axis, state))
                        })
                        .and_then(|(name, axis, state)| {
                            let lowered = state.trim().to_ascii_lowercase();
                            let enabled = match lowered.as_str() {
                                "on" | "true" => true,
                                "off" | "false" => false,
                                _ => return None,
                            };
                            (!name.trim().is_empty() && !axis.trim().is_empty()).then(|| {
                                (name.trim().to_string(), axis.trim().to_string(), enabled)
                            })
                        });
                    match parsed {
                        Some(parsed) => chart_gridlines.push(parsed),
                        None => {
                            eprintln!("error: --chart-gridlines needs NAME=AXIS:on|off like \"Chart 1=y:off\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-series-name" => match p.value("--chart-series-name") {
                Ok(v) => {
                    let parsed = v
                        .split_once('=')
                        .and_then(|(name, rest)| {
                            rest.split_once(':')
                                .map(|(series, text)| (name, series, text))
                        })
                        .and_then(|(name, series, text)| {
                            series
                                .trim()
                                .parse::<u32>()
                                .ok()
                                .filter(|series| *series > 0)
                                .filter(|_| !name.trim().is_empty() && !text.trim().is_empty())
                                .map(|series| {
                                    (name.trim().to_string(), series, text.trim().to_string())
                                })
                        });
                    match parsed {
                        Some(parsed) => chart_series_names.push(parsed),
                        None => {
                            eprintln!("error: --chart-series-name needs NAME=SERIES:TEXT like \"Chart 1=1:Sales\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-type" => match p.value("--chart-type") {
                Ok(v) => match v.split_once('=') {
                    Some((name, kind))
                        if !name.trim().is_empty()
                            && matches!(
                                kind.trim().to_ascii_lowercase().as_str(),
                                "bar" | "line"
                            ) =>
                    {
                        chart_types.push((name.trim().to_string(), kind.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --chart-type needs NAME=bar|line like \"Chart 1=line\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-series-color" => match p.value("--chart-series-color") {
                Ok(v) => {
                    let parsed = v
                        .split_once('=')
                        .and_then(|(name, rest)| {
                            rest.split_once(':')
                                .map(|(series, rgb)| (name, series, rgb))
                        })
                        .and_then(|(name, series, rgb)| {
                            series
                                .trim()
                                .parse::<u32>()
                                .ok()
                                .filter(|series| *series > 0)
                                .filter(|_| !name.trim().is_empty())
                                .map(|series| {
                                    (name.trim().to_string(), series, rgb.trim().to_string())
                                })
                        });
                    match parsed {
                        Some(parsed) => chart_series_colors.push(parsed),
                        None => {
                            eprintln!("error: --chart-series-color needs NAME=SERIES:RGB like \"Chart 1=1:FF0000\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-data-labels" => match p.value("--chart-data-labels") {
                Ok(v) => match v.split_once('=') {
                    Some((name, state))
                        if !name.trim().is_empty()
                            && matches!(
                                state.trim().to_ascii_lowercase().as_str(),
                                "on" | "off" | "true" | "false"
                            ) =>
                    {
                        let enabled =
                            matches!(state.trim().to_ascii_lowercase().as_str(), "on" | "true");
                        chart_data_labels.push((name.trim().to_string(), enabled))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-data-labels needs NAME=on|off like \"Chart 1=on\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-axis-title" => match p.value("--chart-axis-title") {
                Ok(v) => {
                    let parts = v.split_once('=').and_then(|(name, rest)| {
                        rest.split_once(':')
                            .map(|(axis, title)| (name, axis, title))
                    });
                    match parts {
                        Some((name, axis, title))
                            if !name.trim().is_empty()
                                && !axis.trim().is_empty()
                                && !title.trim().is_empty() =>
                        {
                            chart_axis_titles.push((
                                name.trim().to_string(),
                                axis.trim().to_string(),
                                title.trim().to_string(),
                            ))
                        }
                        _ => {
                            eprintln!("error: --chart-axis-title needs NAME=AXIS:TITLE like \"Chart 1=x:Group\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-legend" => match p.value("--chart-legend") {
                Ok(v) => match v.split_once('=') {
                    Some((name, position))
                        if !name.trim().is_empty() && !position.trim().is_empty() =>
                    {
                        chart_legends.push((name.trim().to_string(), position.trim().to_string()))
                    }
                    _ => {
                        eprintln!(
                            "error: --chart-legend needs NAME=POSITION like \"Chart 1=bottom\""
                        );
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--set-chart-title" => match p.value("--set-chart-title") {
                Ok(v) => match v.split_once('=') {
                    Some((name, title)) if !name.trim().is_empty() && !title.trim().is_empty() => {
                        set_chart_title = Some((name.trim().to_string(), title.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --set-chart-title needs NAME=TITLE");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-properties" => {
                clear_properties = true;
            }
            "--right-to-left" => {
                right_to_left = true;
            }
            "--col-breaks" => {
                match p.value("--col-breaks") {
                    Ok(v) => {
                        let parsed: Option<Vec<u32>> = v
                            .split(',')
                            .map(|part| part.trim().parse::<u32>().ok())
                            .collect::<Option<Vec<u32>>>();
                        match parsed {
                            Some(values) if values.iter().all(|col| (1..=16_384).contains(col)) => {
                                col_breaks = values
                            }
                            _ => {
                                eprintln!("error: --col-breaks needs comma-separated columns like \"5,8\"");
                                return 2;
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            "--print-titles" => match p.value("--print-titles") {
                Ok(v) if !v.trim().is_empty() => print_titles = Some(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --print-titles needs a range like \"1:1\"");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--add-col-break" => match p.value("--add-col-break") {
                Ok(v) => match v.trim().parse::<u32>() {
                    Ok(col) if (1..=16_384).contains(&col) => add_col_breaks.push(col),
                    _ => {
                        eprintln!("error: --add-col-break needs a column number 1-16384");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--add-page-break" => match p.value("--add-page-break") {
                Ok(v) => match v.trim().parse::<u32>() {
                    Ok(row) if (1..=1_048_576).contains(&row) => add_page_breaks.push(row),
                    _ => {
                        eprintln!("error: --add-page-break needs a row number 1-1048576");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--row-breaks" => match p.value("--row-breaks") {
                Ok(v) => {
                    let parsed: Option<Vec<u32>> = v
                        .split(',')
                        .map(|part| part.trim().parse::<u32>().ok())
                        .collect::<Option<Vec<u32>>>();
                    match parsed {
                        Some(values) if values.iter().all(|row| (1..=1_048_576).contains(row)) => {
                            row_breaks = values
                        }
                        _ => {
                            eprintln!(
                                "error: --row-breaks needs comma-separated rows like \"10,20\""
                            );
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--resize-chart" => match p.value("--resize-chart") {
                Ok(v) => {
                    let parsed = v.split_once('=').and_then(|(name, size)| {
                        let (width, height) = size.split_once('x')?;
                        let width = width.trim().parse::<u32>().ok()?;
                        let height = height.trim().parse::<u32>().ok()?;
                        if name.trim().is_empty()
                            || !(1..=10_000).contains(&width)
                            || !(1..=10_000).contains(&height)
                        {
                            return None;
                        }
                        Some((name.trim().to_string(), width, height))
                    });
                    match parsed {
                        Some(spec) => resize_chart = Some(spec),
                        None => {
                            eprintln!("error: --resize-chart needs NAME=WIDTHxHEIGHT like \"Chart 1=400x300\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--resize-image" => match p.value("--resize-image") {
                Ok(v) => {
                    let parsed = v.split_once('=').and_then(|(name, size)| {
                        let (width, height) = size.split_once('x')?;
                        let width = width.trim().parse::<u32>().ok()?;
                        let height = height.trim().parse::<u32>().ok()?;
                        if name.trim().is_empty()
                            || !(1..=10_000).contains(&width)
                            || !(1..=10_000).contains(&height)
                        {
                            return None;
                        }
                        Some((name.trim().to_string(), width, height))
                    });
                    match parsed {
                        Some(spec) => resize_image = Some(spec),
                        None => {
                            eprintln!("error: --resize-image needs NAME=WIDTHxHEIGHT like \"Picture 1=100x50\"");
                            return 2;
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--rename-name" => match p.value("--rename-name") {
                Ok(v) => match v.split_once('=') {
                    Some((from, to)) if !from.trim().is_empty() && !to.trim().is_empty() => {
                        rename_name = Some((from.trim().to_string(), to.trim().to_string()))
                    }
                    _ => {
                        eprintln!("error: --rename-name needs OLD=NEW");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-name" => match p.value("--remove-name") {
                Ok(v) if !v.trim().is_empty() => remove_name = Some(v.trim().to_string()),
                Ok(_) => {
                    eprintln!("error: --remove-name needs a defined name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-comment" => match p.value("--remove-comment") {
                Ok(v) if !v.trim().is_empty() => remove_comment = Some(v.to_ascii_uppercase()),
                Ok(_) => {
                    eprintln!("error: --remove-comment needs a cell reference");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--unprotect" => {
                unprotect_sheet = true;
            }
            "--clear-validation" => match p.value("--clear-validation") {
                Ok(v) if !v.trim().is_empty() => clear_validation = Some(v.to_string()),
                Ok(_) => {
                    eprintln!("error: --clear-validation needs a range like B2:B3");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-link" => match p.value("--remove-link") {
                Ok(v) if !v.trim().is_empty() => remove_link = Some(v.to_ascii_uppercase()),
                Ok(_) => {
                    eprintln!("error: --remove-link needs a cell reference");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-print-area" => {
                clear_print_area = true;
            }
            "--clear-header-footer" => {
                clear_header_footer = true;
            }
            "--show-gridlines" => show_gridlines = true,
            "--hide-gridlines" => {
                hide_gridlines = true;
            }
            "--zoom" => match p.value("--zoom") {
                Ok(v) => match v.parse::<u32>() {
                    Ok(percent) if (10..=400).contains(&percent) => zoom = Some(percent),
                    _ => {
                        eprintln!("error: --zoom must be 10-400");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--move-chart" => match p.value("--move-chart") {
                Ok(v) => match v.split_once('=') {
                    Some((name, anchor)) if !name.is_empty() && !anchor.is_empty() => {
                        move_chart = Some((name.to_string(), anchor.to_ascii_uppercase()))
                    }
                    _ => {
                        eprintln!("error: --move-chart needs NAME=ANCHOR like \"Chart 1=F3\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--move-image" => match p.value("--move-image") {
                Ok(v) => match v.split_once('=') {
                    Some((name, anchor)) if !name.is_empty() && !anchor.is_empty() => {
                        move_image = Some((name.to_string(), anchor.to_ascii_uppercase()))
                    }
                    _ => {
                        eprintln!("error: --move-image needs NAME=ANCHOR like \"Picture 1=B3\"");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-chart" => match p.value("--remove-chart") {
                Ok(v) if !v.trim().is_empty() => remove_chart = Some(v),
                Ok(_) => {
                    eprintln!("error: --remove-chart needs a chart name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--remove-image" => match p.value("--remove-image") {
                Ok(v) if !v.trim().is_empty() => remove_image = Some(v),
                Ok(_) => {
                    eprintln!("error: --remove-image needs a picture name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-filter" => {
                clear_filter = true;
            }
            "--clear-freeze" => {
                clear_freeze = true;
            }
            "--show-all-sheets" => {
                show_all_sheets = true;
            }
            "--active-sheet" => match p.value("--active-sheet") {
                Ok(v) if !v.trim().is_empty() => active_sheet = Some(v),
                Ok(_) => {
                    eprintln!("error: --active-sheet needs a sheet name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--pivot" => match p.value("--pivot") {
                Ok(v) if !v.trim().is_empty() => pivot_name = Some(v),
                Ok(_) => {
                    eprintln!("error: --pivot needs a pivot name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--pivot-range" => match p.value("--pivot-range") {
                Ok(v) if v.contains(':') => pivot_range = Some(v),
                Ok(_) => {
                    eprintln!("error: --pivot-range must look like A5:B10");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--pivot-source" => match p.value("--pivot-source") {
                Ok(v) if v.contains(':') => pivot_source = Some(v),
                Ok(_) => {
                    eprintln!("error: --pivot-source must look like A1:B3");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--pivot-row" => match p.value("--pivot-row") {
                Ok(v) if !v.trim().is_empty() => pivot_row = Some(v),
                Ok(_) => {
                    eprintln!("error: --pivot-row needs a field name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--pivot-data" => match p.value("--pivot-data") {
                Ok(v) if !v.trim().is_empty() => pivot_data = Some(v),
                Ok(_) => {
                    eprintln!("error: --pivot-data needs a field name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--check-rule" => match p.value("--check-rule") {
                Ok(v) => match v.split_once('=').and_then(|(range, rest)| {
                    rest.split_once(':')
                        .map(|(formula, color)| (range, formula, color))
                }) {
                    Some((range, formula, color))
                        if !range.is_empty()
                            && !formula.is_empty()
                            && (color.len() == 6 || color.len() == 8)
                            && color.chars().all(|ch| ch.is_ascii_hexdigit()) =>
                    {
                        check_rules.push((
                            range.to_string(),
                            formula.to_string(),
                            color.to_string(),
                        ))
                    }
                    _ => {
                        eprintln!("error: --check-rule needs RANGE=FORMULA:RRGGBB");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--clear-checks" => match p.value("--clear-checks") {
                Ok(v) if v.contains(':') => clear_checks.push(v),
                Ok(_) => {
                    eprintln!("error: --clear-checks needs a range like A1:A5");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--delete-sheet" => match p.value("--delete-sheet") {
                Ok(v) if !v.trim().is_empty() => delete_sheet = Some(v),
                Ok(_) => {
                    eprintln!("error: --delete-sheet needs a sheet name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--copy-sheet" => match p.value("--copy-sheet") {
                Ok(v) => match v.split_once('=') {
                    Some((source, new)) if !source.is_empty() && !new.is_empty() => {
                        copy_sheet = Some((source.to_string(), new.to_string()))
                    }
                    _ => {
                        eprintln!("error: --copy-sheet needs SOURCE=NEW");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--unmerge" => match p.value("--unmerge") {
                Ok(v) if v.contains(':') => unmerge_ranges.push(v),
                Ok(_) => {
                    eprintln!("error: --unmerge needs a range like A1:B1");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--table" => match p.value("--table") {
                Ok(v) if !v.trim().is_empty() => table_name = Some(v),
                Ok(_) => {
                    eprintln!("error: --table needs a table name");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--table-range" => match p.value("--table-range") {
                Ok(v) if v.contains(':') => table_range = Some(v),
                Ok(_) => {
                    eprintln!("error: --table-range must look like A1:C4");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--image" => match p.value("--image") {
                Ok(v) => match v.rsplit_once('=') {
                    Some((src, anchor)) if !src.is_empty() && !anchor.is_empty() => {
                        image_specs.push((src.to_string(), anchor.to_ascii_uppercase()))
                    }
                    _ => {
                        eprintln!("error: --image needs SRC=ANCHOR like logo.png=A1");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--border" => match p.value("--border") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, rest))
                        if !cell.is_empty()
                            && rest
                                .split_once(':')
                                .map(|(style, rgb)| {
                                    ["thin", "medium", "thick", "dashed", "dotted", "double"]
                                        .contains(&style)
                                        && (rgb.len() == 6 || rgb.len() == 8)
                                        && rgb.chars().all(|ch| ch.is_ascii_hexdigit())
                                })
                                .unwrap_or(false) =>
                    {
                        let (style, rgb) = rest.split_once(':').unwrap();
                        border_specs.push((
                            cell.to_ascii_uppercase(),
                            style.to_string(),
                            rgb.to_string(),
                        ))
                    }
                    _ => {
                        eprintln!("error: --border needs CELL=STYLE:RRGGBB (STYLE=thin|medium|thick|dashed|dotted|double)");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--rename-sheet" => match p.value("--rename-sheet") {
                Ok(v) => match v.split_once('=') {
                    Some((old, new)) if !old.is_empty() && !new.is_empty() => {
                        rename_sheet = Some((old.to_string(), new.to_string()))
                    }
                    _ => {
                        eprintln!("error: --rename-sheet needs OLD=NEW");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--font-color" => match p.value("--font-color") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, rgb))
                        if !cell.is_empty()
                            && (rgb.len() == 6 || rgb.len() == 8)
                            && rgb.chars().all(|ch| ch.is_ascii_hexdigit()) =>
                    {
                        font_colors.push((cell.to_ascii_uppercase(), rgb.to_string()))
                    }
                    _ => {
                        eprintln!("error: --font-color needs CELL=RRGGBB");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--caches" => {
                caches = true;
            }
            "--pivots" => {
                pivots = true;
            }
            "--tables" => {
                tables = true;
            }
            "--images" => {
                images = true;
            }
            "--sheets" => {
                sheets = true;
            }
            "--borders" => match p.value("--borders") {
                Ok(v) if !v.trim().is_empty() => border_cells = Some(v),
                Ok(_) => {
                    eprintln!("error: --borders needs cell references like A1,B2");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--align" => match p.value("--align") {
                Ok(v) if !v.trim().is_empty() => align_cells = Some(v),
                Ok(_) => {
                    eprintln!("error: --align needs cell references like A1,B2");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--style-font" => match p.value("--style-font") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, font)) if !cell.is_empty() && !font.is_empty() => {
                        style_specs.push(csvx_core::xlsx::CellStyleSpec {
                            cell: cell.to_ascii_uppercase(),
                            font: Some(font.to_string()),
                            bold: false,
                            italic: false,
                            fill: None,
                            border: false,
                        })
                    }
                    _ => {
                        eprintln!("error: --style-font needs CELL=FONT");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--style-bold" => match p.value("--style-bold") {
                Ok(v) if !v.is_empty() => style_specs.push(csvx_core::xlsx::CellStyleSpec {
                    cell: v.to_ascii_uppercase(),
                    font: None,
                    bold: true,
                    italic: false,
                    fill: None,
                    border: false,
                }),
                _ => {
                    eprintln!("error: --style-bold needs a cell reference");
                    return 2;
                }
            },
            "--style-fill" => match p.value("--style-fill") {
                Ok(v) => match v.split_once('=') {
                    Some((cell, fill))
                        if !cell.is_empty()
                            && (fill.len() == 6 || fill.len() == 8)
                            && fill.chars().all(|ch| ch.is_ascii_hexdigit()) =>
                    {
                        style_specs.push(csvx_core::xlsx::CellStyleSpec {
                            cell: cell.to_ascii_uppercase(),
                            font: None,
                            bold: false,
                            italic: false,
                            fill: Some(fill.to_string()),
                            border: false,
                        })
                    }
                    _ => {
                        eprintln!("error: --style-fill needs CELL=RRGGBB");
                        return 2;
                    }
                },
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--style-border" => match p.value("--style-border") {
                Ok(v) if !v.is_empty() => style_specs.push(csvx_core::xlsx::CellStyleSpec {
                    cell: v.to_ascii_uppercase(),
                    font: None,
                    bold: false,
                    italic: false,
                    fill: None,
                    border: true,
                }),
                _ => {
                    eprintln!("error: --style-border needs a cell reference");
                    return 2;
                }
            },
            "--styles" => match p.value("--styles") {
                Ok(v) if !v.trim().is_empty() => style_cells = Some(v),
                Ok(_) => {
                    eprintln!("error: --styles needs cell references like A1,B2");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--theme-accent" => match p.value("--theme-accent") {
                Ok(v)
                    if (v.len() == 6 || v.len() == 8)
                        && v.chars().all(|ch| ch.is_ascii_hexdigit()) =>
                {
                    theme_accent = Some(v)
                }
                Ok(_) => {
                    eprintln!("error: --theme-accent must be 6 or 8 hex digits");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--theme-font" => match p.value("--theme-font") {
                Ok(v) if !v.trim().is_empty() && v.chars().count() <= 100 => theme_font = Some(v),
                Ok(_) => {
                    eprintln!("error: --theme-font must be 1-100 characters");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--hide-row" => match p
                .value("--hide-row")
                .and_then(|v| v.parse::<u32>().map_err(|_| "bad --hide-row".to_string()))
            {
                Ok(v) if v > 0 => hide_rows.push(v),
                _ => {
                    eprintln!("error: --hide-row must be a positive row number");
                    return 2;
                }
            },
            "--hide-column" => match p.value("--hide-column") {
                Ok(v) if !v.is_empty() && v.chars().all(|ch| ch.is_ascii_alphabetic()) => {
                    hide_columns.push(v.to_ascii_uppercase())
                }
                _ => {
                    eprintln!("error: --hide-column must be column letters like A or B");
                    return 2;
                }
            },
            "--chart-kind" => match p.value("--chart-kind") {
                Ok(v) if v == "bar" || v == "line" => chart_kind = Some(v),
                Ok(_) => {
                    eprintln!("error: --chart-kind must be bar or line");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-title" => match p.value("--chart-title") {
                Ok(v) if !v.trim().is_empty() => chart_title = Some(v),
                Ok(_) => {
                    eprintln!("error: --chart-title must not be empty");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-categories" => match p.value("--chart-categories") {
                Ok(v) => chart_categories = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--chart-series" => match p.value("--chart-series") {
                Ok(v) => chart_series.push(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--link" => match p.value("--link") {
                Ok(v) => link_specs.push(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--comment" => match p.value("--comment") {
                Ok(v) => comment_specs.push(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--comment-author" => match p.value("--comment-author") {
                Ok(v) if v.chars().count() <= 54 => comment_author = Some(v),
                Ok(_) => {
                    eprintln!("error: --comment-author must be 54 characters or fewer");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--tab-color" => match p.value("--tab-color") {
                Ok(v)
                    if (v.len() == 6 || v.len() == 8)
                        && v.chars().all(|ch| ch.is_ascii_hexdigit()) =>
                {
                    tab_color = Some(v)
                }
                Ok(_) => {
                    eprintln!("error: --tab-color must be 6 or 8 hex digits");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--outline-row" => match p.value("--outline-row") {
                Ok(v) => outline_rows.push(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--header" => match p.value("--header") {
                Ok(v) if v.chars().count() <= 255 => header_text = Some(v),
                Ok(_) => {
                    eprintln!("error: --header must be 255 characters or fewer");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--footer" => match p.value("--footer") {
                Ok(v) if v.chars().count() <= 255 => footer_text = Some(v),
                Ok(_) => {
                    eprintln!("error: --footer must be 255 characters or fewer");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--margin-left" => match p.value("--margin-left").and_then(|v| {
                v.parse::<f64>()
                    .map_err(|_| "bad --margin-left".to_string())
            }) {
                Ok(v) if (0.0..=10.0).contains(&v) => margin_left = Some(v),
                _ => {
                    eprintln!("error: --margin-left must be 0-10");
                    return 2;
                }
            },
            "--margin-right" => match p.value("--margin-right").and_then(|v| {
                v.parse::<f64>()
                    .map_err(|_| "bad --margin-right".to_string())
            }) {
                Ok(v) if (0.0..=10.0).contains(&v) => margin_right = Some(v),
                _ => {
                    eprintln!("error: --margin-right must be 0-10");
                    return 2;
                }
            },
            "--margin-top" => match p
                .value("--margin-top")
                .and_then(|v| v.parse::<f64>().map_err(|_| "bad --margin-top".to_string()))
            {
                Ok(v) if (0.0..=10.0).contains(&v) => margin_top = Some(v),
                _ => {
                    eprintln!("error: --margin-top must be 0-10");
                    return 2;
                }
            },
            "--margin-bottom" => match p.value("--margin-bottom").and_then(|v| {
                v.parse::<f64>()
                    .map_err(|_| "bad --margin-bottom".to_string())
            }) {
                Ok(v) if (0.0..=10.0).contains(&v) => margin_bottom = Some(v),
                _ => {
                    eprintln!("error: --margin-bottom must be 0-10");
                    return 2;
                }
            },
            "--margin-header" => match p.value("--margin-header").and_then(|v| {
                v.parse::<f64>()
                    .map_err(|_| "bad --margin-header".to_string())
            }) {
                Ok(v) if (0.0..=10.0).contains(&v) => margin_header = Some(v),
                _ => {
                    eprintln!("error: --margin-header must be 0-10");
                    return 2;
                }
            },
            "--margin-footer" => match p.value("--margin-footer").and_then(|v| {
                v.parse::<f64>()
                    .map_err(|_| "bad --margin-footer".to_string())
            }) {
                Ok(v) if (0.0..=10.0).contains(&v) => margin_footer = Some(v),
                _ => {
                    eprintln!("error: --margin-footer must be 0-10");
                    return 2;
                }
            },
            "--orientation" => match p.value("--orientation") {
                Ok(v) if v == "portrait" || v == "landscape" => orientation = Some(v),
                Ok(_) => {
                    eprintln!("error: --orientation must be portrait or landscape");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--paper-size" => match p
                .value("--paper-size")
                .and_then(|v| v.parse::<u32>().map_err(|_| "bad --paper-size".to_string()))
            {
                Ok(v) if v > 0 && v <= 118 => paper_size = Some(v),
                Ok(_) => {
                    eprintln!("error: --paper-size must be 1-118");
                    return 2;
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--fit-to-width" => match p.value("--fit-to-width").and_then(|v| {
                v.parse::<u32>()
                    .map_err(|_| "bad --fit-to-width".to_string())
            }) {
                Ok(v) if v > 0 && v <= 32767 => fit_to_width = Some(v),
                _ => {
                    eprintln!("error: --fit-to-width must be 1-32767");
                    return 2;
                }
            },
            "--fit-to-height" => match p.value("--fit-to-height").and_then(|v| {
                v.parse::<u32>()
                    .map_err(|_| "bad --fit-to-height".to_string())
            }) {
                Ok(v) if v > 0 && v <= 32767 => fit_to_height = Some(v),
                _ => {
                    eprintln!("error: --fit-to-height must be 1-32767");
                    return 2;
                }
            },
            "--scale" => match p
                .value("--scale")
                .and_then(|v| v.parse::<u32>().map_err(|_| "bad --scale".to_string()))
            {
                Ok(v) if (10..=400).contains(&v) => scale = Some(v),
                _ => {
                    eprintln!("error: --scale must be 10-400");
                    return 2;
                }
            },
            "--print-area" => match p.value("--print-area") {
                Ok(v) => print_area = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--title" => match p.value("--title") {
                Ok(v) => title = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--merge" => match p.value("--merge") {
                Ok(v) => merges.extend(
                    v.split(',')
                        .map(|range| range.trim().to_string())
                        .filter(|range| !range.is_empty()),
                ),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--hide-sheet" => match p.value("--hide-sheet") {
                Ok(v) => hide_sheets.push(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--author" => match p.value("--author") {
                Ok(v) => author = Some(v),
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--json" => formats_json = true,
            "--number-format-raw" => match p.value("--number-format-raw") {
                Ok(v) => number_format_raw = Some(v),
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
            "--sheet" => match p.value("--sheet") {
                Ok(v) => sheet = Some(v),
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
            "--from" => match p.value("--from") {
                Ok(v) => from = v,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "--to" => match p.value("--to") {
                Ok(v) => to = v,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            "-q" | "--quiet" => quiet = true,
            "-h" | "--help" => {
                print_command_help("convert");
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
        eprintln!("error: convert needs an <input> path");
        return 2;
    };
    if let Err(code) = check_input_exists(&input) {
        return code;
    }

    if formats_json
        && !show_formats
        && !protection
        && !validations
        && !formulas
        && !conditional_formats
        && !sheet_view
        && !show_headers
        && !merged_ranges
        && !column_widths
        && !row_heights
        && !sheet_visibility
        && !properties
        && !page_setup
        && !print_layout
        && !header_footer
        && !outline
        && !tabs
        && !comments
        && !links
        && !names
        && !dimension
        && !charts
        && !hidden
        && !theme
        && style_cells.is_none()
        && align_cells.is_none()
        && border_cells.is_none()
        && !sheets
        && !images
        && !tables
        && !pivots
        && !caches
        && !break_lines
        && !cell_values
        && !workbook_protection
        && !read_custom_props
        && !read_sheet_format
    {
        eprintln!("error: --json needs --formats or --protection");
        return 2;
    }

    if caches {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
            || style_cells.is_some()
            || align_cells.is_some()
            || border_cells.is_some()
            || sheets
            || images
            || tables
            || pivots
        {
            eprintln!("error: --caches cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --caches needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --caches cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --caches --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let list = match csvx_core::xlsx::xlsx_pivot_caches(&input) {
            Ok(list) => list,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!("[");
            for (index, cache) in list.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                let fields = cache
                    .fields
                    .iter()
                    .map(|field| json_string(field))
                    .collect::<Vec<_>>()
                    .join(",");
                print!(
                    "{{\"cacheId\":{},\"source\":{},\"fields\":[{}],\"records\":{}}}",
                    cache.cache_id,
                    json_string(&cache.source_range),
                    fields,
                    cache.record_count
                );
            }
            println!("]");
        } else {
            for cache in &list {
                println!(
                    "cache{} {} {} records={}",
                    cache.cache_id,
                    cache.source_range,
                    cache.fields.join(","),
                    cache.record_count
                );
            }
        }
        return 0;
    }

    if pivots {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
            || style_cells.is_some()
            || align_cells.is_some()
            || border_cells.is_some()
            || sheets
            || images
            || tables
        {
            eprintln!("error: --pivots cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --pivots needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --pivots cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --pivots --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_pivot_tables(&input, sheet_arg) {
                Ok(list) => entries.push((name.clone(), list)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, list)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"pivots\":[", json_string(sheet_name));
                for (position, pivot) in list.iter().enumerate() {
                    if position > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"name\":{},\"cacheId\":{},\"range\":{}}}",
                        json_string(&pivot.name),
                        pivot.cache_id,
                        json_string(&pivot.range)
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else {
            for (sheet_name, list) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for pivot in list {
                    println!("{} cache{} {}", pivot.name, pivot.cache_id, pivot.range);
                }
            }
        }
        return 0;
    }

    if tables {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
            || style_cells.is_some()
            || align_cells.is_some()
            || border_cells.is_some()
            || sheets
            || images
        {
            eprintln!("error: --tables cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --tables needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --tables cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --tables --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_tables(&input, sheet_arg) {
                Ok(list) => entries.push((name.clone(), list)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, list)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"tables\":[", json_string(sheet_name));
                for (position, table) in list.iter().enumerate() {
                    if position > 0 {
                        print!(",");
                    }
                    let columns = table
                        .columns
                        .iter()
                        .map(|column| json_string(column))
                        .collect::<Vec<_>>()
                        .join(",");
                    print!(
                        "{{\"name\":{},\"range\":{},\"columns\":[{}]}}",
                        json_string(&table.name),
                        json_string(&table.range),
                        columns
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else {
            for (sheet_name, list) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for table in list {
                    println!("{} {} {}", table.name, table.range, table.columns.join(","));
                }
            }
        }
        return 0;
    }

    if images {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
            || style_cells.is_some()
            || align_cells.is_some()
            || border_cells.is_some()
            || sheets
        {
            eprintln!("error: --images cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --images needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --images cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --images --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_images(&input, sheet_arg) {
                Ok(list) => entries.push((name.clone(), list)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, list)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"images\":[", json_string(sheet_name));
                for (position, image) in list.iter().enumerate() {
                    if position > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"name\":{},\"anchor\":{},\"media\":{}}}",
                        json_optional(&image.name),
                        json_optional(&image.anchor),
                        json_string(&image.media)
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else {
            for (sheet_name, list) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for image in list {
                    println!(
                        "{} {} {}",
                        image.name.as_deref().unwrap_or(""),
                        image.anchor.as_deref().unwrap_or(""),
                        image.media
                    );
                }
            }
        }
        return 0;
    }

    if sheets {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
            || style_cells.is_some()
            || align_cells.is_some()
        {
            eprintln!("error: --sheets cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --sheets needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --sheets cannot be combined with output flags");
            return 2;
        }
        let names = match csvx_core::xlsx::xlsx_sheet_names(&input) {
            Ok(names) => names,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!("{{\"sheets\":[");
            for (index, name) in names.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{}", json_string(name));
            }
            println!("]}}");
        } else {
            for (index, name) in names.iter().enumerate() {
                println!("{} {}", index + 1, name);
            }
        }
        return 0;
    }

    if let Some(cells) = border_cells.as_deref() {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
            || style_cells.is_some()
            || align_cells.is_some()
        {
            eprintln!("error: --borders cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --borders needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --borders cannot be combined with output flags");
            return 2;
        }
        if all_sheets {
            eprintln!("error: --borders reads one sheet and cannot use --all-sheets");
            return 2;
        }
        let refs: Vec<String> = cells
            .split(',')
            .map(|cell| cell.trim().to_ascii_uppercase())
            .filter(|cell| !cell.is_empty())
            .collect();
        if refs.is_empty() {
            eprintln!("error: --borders needs cell references like A1,B2");
            return 2;
        }
        let styles = match csvx_core::xlsx::xlsx_cell_styles(&input, sheet.as_deref(), &refs) {
            Ok(styles) => styles,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!(
                "{{\"sheet\":{},\"cells\":[",
                json_string(sheet.as_deref().unwrap_or(""))
            );
            for (index, style) in styles.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"cell\":{},\"border\":{},\"style\":{},\"color\":{}}}",
                    json_string(&style.cell),
                    style.border,
                    json_optional(&style.border_style),
                    json_optional(&style.border_color)
                );
            }
            println!("]}}");
        } else {
            for style in &styles {
                println!(
                    "{} border={} style={} color={}",
                    style.cell,
                    style.border,
                    style.border_style.as_deref().unwrap_or(""),
                    style.border_color.as_deref().unwrap_or("")
                );
            }
        }
        return 0;
    }

    if let Some(cells) = align_cells.as_deref() {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
            || style_cells.is_some()
        {
            eprintln!("error: --align cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --align needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --align cannot be combined with output flags");
            return 2;
        }
        if all_sheets {
            eprintln!("error: --align reads one sheet and cannot use --all-sheets");
            return 2;
        }
        let refs: Vec<String> = cells
            .split(',')
            .map(|cell| cell.trim().to_ascii_uppercase())
            .filter(|cell| !cell.is_empty())
            .collect();
        if refs.is_empty() {
            eprintln!("error: --align needs cell references like A1,B2");
            return 2;
        }
        let rows = match csvx_core::xlsx::xlsx_cell_alignment(&input, sheet.as_deref(), &refs) {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!(
                "{{\"sheet\":{},\"cells\":[",
                json_string(sheet.as_deref().unwrap_or(""))
            );
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"cell\":{},\"horizontal\":{},\"vertical\":{},\"wrap\":{}}}",
                    json_string(&row.cell),
                    json_optional(&row.horizontal),
                    json_optional(&row.vertical),
                    row.wrap
                );
            }
            println!("]}}");
        } else {
            for row in &rows {
                println!(
                    "{} horizontal={} vertical={} wrap={}",
                    row.cell,
                    row.horizontal.as_deref().unwrap_or(""),
                    row.vertical.as_deref().unwrap_or(""),
                    row.wrap
                );
            }
        }
        return 0;
    }

    if let Some(cells) = style_cells.as_deref() {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
            || theme
        {
            eprintln!("error: --styles cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --styles needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --styles cannot be combined with output flags");
            return 2;
        }
        if all_sheets {
            eprintln!("error: --styles reads one sheet and cannot use --all-sheets");
            return 2;
        }
        let refs: Vec<String> = cells
            .split(',')
            .map(|cell| cell.trim().to_ascii_uppercase())
            .filter(|cell| !cell.is_empty())
            .collect();
        if refs.is_empty() {
            eprintln!("error: --styles needs cell references like A1,B2");
            return 2;
        }
        let styles = match csvx_core::xlsx::xlsx_cell_styles(&input, sheet.as_deref(), &refs) {
            Ok(styles) => styles,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!(
                "{{\"sheet\":{},\"cells\":[",
                json_string(sheet.as_deref().unwrap_or(""))
            );
            for (index, style) in styles.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"cell\":{},\"font\":{},\"bold\":{},\"italic\":{},\"color\":{},\"fill\":{},\"border\":{},\"border_style\":{},\"border_color\":{}}}",
                    json_string(&style.cell),
                    json_optional(&style.font),
                    style.bold,
                    style.italic,
                    json_optional(&style.color),
                    json_optional(&style.fill),
                    style.border,
                    json_optional(&style.border_style),
                    json_optional(&style.border_color)
                );
            }
            println!("]}}");
        } else {
            for style in &styles {
                println!(
                    "{} font={} bold={} italic={} color={} fill={} border={} border_style={} border_color={}",
                    style.cell,
                    style.font.as_deref().unwrap_or(""),
                    style.bold,
                    style.italic,
                    style.color.as_deref().unwrap_or(""),
                    style.fill.as_deref().unwrap_or(""),
                    style.border,
                    style.border_style.as_deref().unwrap_or(""),
                    style.border_color.as_deref().unwrap_or("")
                );
            }
        }
        return 0;
    }

    if theme {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
            || hidden
        {
            eprintln!("error: --theme cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --theme needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --theme cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() || all_sheets {
            eprintln!(
                "error: --theme reports the workbook theme and takes no --sheet/--all-sheets"
            );
            return 2;
        }
        let info = match csvx_core::xlsx::xlsx_theme(&input) {
            Ok(info) => info,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!(
                "{{\"name\":{},\"major_font\":{},\"minor_font\":{},\"colors\":[",
                json_string(&info.name),
                json_optional(&info.major_font),
                json_optional(&info.minor_font)
            );
            for (index, color) in info.colors.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"slot\":{},\"rgb\":{}}}",
                    json_string(&color.slot),
                    json_string(&color.rgb)
                );
            }
            println!("]}}");
        } else {
            println!("name={}", info.name);
            println!("major_font={}", info.major_font.as_deref().unwrap_or(""));
            println!("minor_font={}", info.minor_font.as_deref().unwrap_or(""));
            for color in &info.colors {
                println!("{}={}", color.slot, color.rgb);
            }
        }
        return 0;
    }

    if hidden {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
            || charts
        {
            eprintln!("error: --hidden cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --hidden needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --hidden cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --hidden --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_hidden_layout(&input, sheet_arg) {
                Ok(layout) => entries.push((sheet_arg.unwrap_or("").to_string(), layout)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, layout)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"rows\":{:?},\"columns\":{:?}}}",
                    json_string(sheet_name),
                    layout.rows,
                    layout.columns
                );
            }
            println!("]");
        } else {
            for (sheet_name, layout) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "rows={} columns={}",
                    layout
                        .rows
                        .iter()
                        .map(|row| row.to_string())
                        .collect::<Vec<_>>()
                        .join(","),
                    layout.columns.join(",")
                );
            }
        }
        return 0;
    }

    if charts {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
            || dimension
        {
            eprintln!("error: --charts cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --charts needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --charts cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --charts --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_charts(&input, sheet_arg) {
                Ok(list) => entries.push((sheet_arg.unwrap_or("").to_string(), list)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, list)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"charts\":[", json_string(sheet_name));
                for (position, chart) in list.iter().enumerate() {
                    if position > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"kind\":{},\"title\":{},\"series\":{}}}",
                        json_string(&chart.kind),
                        json_optional(&chart.title),
                        {
                            let mut out = String::from("[");
                            for (series_index, series) in chart.series.iter().enumerate() {
                                if series_index > 0 {
                                    out.push(',');
                                }
                                out.push_str(&json_string(series));
                            }
                            out.push(']');
                            out
                        }
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else {
            for (sheet_name, list) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for chart in list {
                    println!(
                        "{} [{}] series={}",
                        chart.kind,
                        chart.title.as_deref().unwrap_or(""),
                        chart.series.join(",")
                    );
                }
            }
        }
        return 0;
    }

    if dimension {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
            || names
        {
            eprintln!("error: --dimension cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --dimension needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --dimension cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --dimension --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_sheet_dimension(&input, sheet_arg) {
                Ok(dim) => entries.push(dim),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, entry) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"range\":{},\"rows\":{},\"cols\":{}}}",
                    json_string(&entry.sheet),
                    json_string(&entry.range),
                    entry.rows,
                    entry.cols
                );
            }
            println!("]");
        } else {
            for entry in &entries {
                println!(
                    "{}: {} rows={} cols={}",
                    entry.sheet, entry.range, entry.rows, entry.cols
                );
            }
        }
        return 0;
    }

    if names {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
            || links
        {
            eprintln!("error: --names cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --names needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --names cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() || all_sheets {
            eprintln!("error: --names reports workbook names and takes no --sheet/--all-sheets");
            return 2;
        }
        let entries = match csvx_core::xlsx::xlsx_defined_names(&input) {
            Ok(entries) => entries,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!("[");
            for (index, entry) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"name\":{},\"value\":{},\"scope\":{},\"hidden\":{}}}",
                    json_string(&entry.name),
                    json_string(&entry.value),
                    json_optional(&entry.scope),
                    entry.hidden
                );
            }
            println!("]");
        } else {
            for entry in &entries {
                let scope = entry
                    .scope
                    .as_deref()
                    .map(|scope| format!(" (scope={scope})"))
                    .unwrap_or_default();
                println!(
                    "{} = {}{}{}",
                    entry.name,
                    entry.value,
                    scope,
                    if entry.hidden { " (hidden)" } else { "" }
                );
            }
        }
        return 0;
    }

    if links {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
            || comments
        {
            eprintln!("error: --links cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --links needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --links cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --links --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_hyperlinks(&input, sheet_arg) {
                Ok(list) => entries.push((sheet_arg.unwrap_or("").to_string(), list)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, list)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"links\":[", json_string(sheet_name));
                for (position, link) in list.iter().enumerate() {
                    if position > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"cell\":{},\"target\":{},\"display\":{},\"internal\":{}}}",
                        json_string(&link.cell),
                        json_string(&link.target),
                        json_optional(&link.display),
                        link.internal
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else {
            for (sheet_name, list) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for link in list {
                    println!(
                        "{} -> {}{}",
                        link.cell,
                        link.target,
                        link.display
                            .as_deref()
                            .map(|text| format!(" [{text}]"))
                            .unwrap_or_default()
                    );
                }
            }
        }
        return 0;
    }

    if comments {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || tabs
        {
            eprintln!("error: --comments cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --comments needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --comments cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --comments --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_comments(&input, sheet_arg) {
                Ok(list) => entries.push((sheet_arg.unwrap_or("").to_string(), list)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, list)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"comments\":[", json_string(sheet_name));
                for (position, comment) in list.iter().enumerate() {
                    if position > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"cell\":{},\"author\":{},\"text\":{}}}",
                        json_string(&comment.cell),
                        json_optional(&comment.author),
                        json_string(&comment.text)
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else {
            for (sheet_name, list) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for comment in list {
                    println!(
                        "{} [{}] {}",
                        comment.cell,
                        comment.author.as_deref().unwrap_or(""),
                        comment.text
                    );
                }
            }
        }
        return 0;
    }

    if tabs {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
        {
            eprintln!("error: --tabs cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --tabs needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --tabs cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() || all_sheets {
            eprintln!("error: --tabs reports all sheets and takes no --sheet/--all-sheets");
            return 2;
        }
        let colors = match csvx_core::xlsx::xlsx_sheet_tab_colors(&input) {
            Ok(colors) => colors,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!("[");
            for (index, entry) in colors.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"color\":{}}}",
                    json_string(&entry.sheet),
                    json_optional(&entry.color)
                );
            }
            println!("]");
        } else {
            for entry in &colors {
                println!("{}={}", entry.sheet, entry.color.as_deref().unwrap_or(""));
            }
        }
        return 0;
    }

    if cell_values {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
            || break_lines
        {
            eprintln!("error: --cell-values cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --cell-values needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --cell-values cannot be combined with output flags");
            return 2;
        }
        let values = match csvx_core::xlsx::xlsx_cell_values(&input, None) {
            Ok(values) => values,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!("{{\"cells\":[");
            for (index, entry) in values.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"cell\":\"{}\",\"kind\":\"{}\",\"value\":\"{}\"}}",
                    entry.cell,
                    entry.kind,
                    entry.value.replace('\\', "\\\\").replace('"', "\\\"")
                );
            }
            println!("]}}");
        } else {
            for entry in &values {
                println!("{} [{}] {}", entry.cell, entry.kind, entry.value);
            }
        }
        return 0;
    }

    if break_lines {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
            || outline
        {
            eprintln!("error: --break-lines cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --break-lines needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --break-lines cannot be combined with output flags");
            return 2;
        }
        let rows = match csvx_core::xlsx::xlsx_row_breaks(&input) {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        let cols = match csvx_core::xlsx::xlsx_col_breaks(&input) {
            Ok(cols) => cols,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!("{{\"rowBreaks\":[");
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{row}");
            }
            print!("],\"colBreaks\":[");
            for (index, col) in cols.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{col}");
            }
            println!("]}}");
        } else {
            for row in &rows {
                println!("row break: {row}");
            }
            for col in &cols {
                println!("col break: {col}");
            }
        }
        return 0;
    }

    if outline {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
            || header_footer
        {
            eprintln!("error: --outline cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --outline needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --outline cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --outline --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_outline(&input, sheet_arg) {
                Ok(info) => entries.push((sheet_arg.unwrap_or("").to_string(), info)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, info)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                let groups = |groups: &[csvx_core::xlsx::OutlineGroup]| {
                    let mut out = String::from("[");
                    for (position, group) in groups.iter().enumerate() {
                        if position > 0 {
                            out.push(',');
                        }
                        out.push_str(&format!(
                            "{{\"index\":{},\"level\":{},\"hidden\":{},\"collapsed\":{}}}",
                            json_string(&group.index),
                            group.level,
                            group.hidden,
                            group.collapsed
                        ));
                    }
                    out.push(']');
                    out
                };
                print!(
                    "{{\"sheet\":{},\"rows\":{},\"cols\":{}}}",
                    json_string(sheet_name),
                    groups(&info.rows),
                    groups(&info.cols)
                );
            }
            println!("]");
        } else {
            for (sheet_name, info) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for group in &info.rows {
                    println!(
                        "row {} level={} hidden={} collapsed={}",
                        group.index, group.level, group.hidden, group.collapsed
                    );
                }
                for group in &info.cols {
                    println!(
                        "col {} level={} hidden={} collapsed={}",
                        group.index, group.level, group.hidden, group.collapsed
                    );
                }
            }
        }
        return 0;
    }

    if header_footer {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
            || print_layout
        {
            eprintln!("error: --header-footer cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --header-footer needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --header-footer cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --header-footer --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_header_footer(&input, sheet_arg) {
                Ok(info) => entries.push((sheet_arg.unwrap_or("").to_string(), info)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, info)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"odd_header\":{},\"odd_footer\":{},\"even_header\":{},\"even_footer\":{},\"first_header\":{},\"first_footer\":{}}}",
                    json_string(sheet_name),
                    json_optional(&info.odd_header),
                    json_optional(&info.odd_footer),
                    json_optional(&info.even_header),
                    json_optional(&info.even_footer),
                    json_optional(&info.first_header),
                    json_optional(&info.first_footer)
                );
            }
            println!("]");
        } else {
            for (sheet_name, info) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!("odd_header={}", info.odd_header.as_deref().unwrap_or(""));
                println!("odd_footer={}", info.odd_footer.as_deref().unwrap_or(""));
                println!("even_header={}", info.even_header.as_deref().unwrap_or(""));
                println!(
                    "first_header={}",
                    info.first_header.as_deref().unwrap_or("")
                );
            }
        }
        return 0;
    }

    if print_layout {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
            || page_setup
        {
            eprintln!("error: --print-layout cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --print-layout needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --print-layout cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --print-layout --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_print_layout(&input, sheet_arg) {
                Ok(layout) => entries.push((sheet_arg.unwrap_or("").to_string(), layout)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, layout)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"print_area\":{},\"margins\":{}",
                    json_string(sheet_name),
                    json_optional(&layout.print_area),
                    match layout.margins.as_ref() {
                        Some(margins) => format!(
                            "{{\"left\":{},\"right\":{},\"top\":{},\"bottom\":{},\"header\":{},\"footer\":{}}}",
                            margins.left, margins.right, margins.top, margins.bottom, margins.header, margins.footer
                        ),
                        None => "null".to_string(),
                    }
                );
                print!("}}");
            }
            println!("]");
        } else {
            for (sheet_name, layout) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "print_area={} margins={}",
                    layout.print_area.as_deref().unwrap_or(""),
                    layout
                        .margins
                        .as_ref()
                        .map(|m| format!(
                            "left={} right={} top={} bottom={} header={} footer={}",
                            m.left, m.right, m.top, m.bottom, m.header, m.footer
                        ))
                        .unwrap_or_default()
                );
            }
        }
        return 0;
    }

    if page_setup {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
            || properties
        {
            eprintln!("error: --page-setup cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --page-setup needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --page-setup cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --page-setup --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_page_setup(&input, sheet_arg) {
                Ok(setup) => entries.push((sheet_arg.unwrap_or("").to_string(), setup)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, setup)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                let orientation = match setup.orientation.as_deref() {
                    Some(value) => json_string(value),
                    None => "null".to_string(),
                };
                let field = |value: Option<u32>| match value {
                    Some(value) => value.to_string(),
                    None => "null".to_string(),
                };
                let paper_name = match setup.paper_size.and_then(csvx_core::xlsx::paper_size_name) {
                    Some(name) => json_string(name),
                    None => "null".to_string(),
                };
                print!(
                    "{{\"sheet\":{},\"orientation\":{},\"paper_size\":{},\"paper_size_name\":{},\"fit_to_width\":{},\"fit_to_height\":{},\"scale\":{}}}",
                    json_string(sheet_name),
                    orientation,
                    field(setup.paper_size),
                    paper_name,
                    field(setup.fit_to_width),
                    field(setup.fit_to_height),
                    field(setup.scale)
                );
            }
            println!("]");
        } else {
            for (sheet_name, setup) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "orientation={} paper_size={} fit_to_width={} fit_to_height={} scale={}",
                    setup.orientation.as_deref().unwrap_or(""),
                    setup.paper_size.map(|v| v.to_string()).unwrap_or_default(),
                    setup
                        .fit_to_width
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    setup
                        .fit_to_height
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    setup.scale.map(|v| v.to_string()).unwrap_or_default()
                );
            }
        }
        return 0;
    }

    if properties {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
            || sheet_visibility
        {
            eprintln!("error: --properties cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --properties needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --properties cannot be combined with output flags");
            return 2;
        }
        let core = match csvx_core::xlsx::xlsx_core_properties(&input) {
            Ok(core) => core,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            println!(
                "{{\"title\":{},\"creator\":{},\"created\":{},\"modified\":{}}}",
                json_optional(&core.title),
                json_optional(&core.creator),
                json_optional(&core.created),
                json_optional(&core.modified)
            );
        } else {
            println!("title={}", core.title.as_deref().unwrap_or(""));
            println!("creator={}", core.creator.as_deref().unwrap_or(""));
            println!("created={}", core.created.as_deref().unwrap_or(""));
            println!("modified={}", core.modified.as_deref().unwrap_or(""));
        }
        return 0;
    }

    if sheet_visibility {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
            || row_heights
        {
            eprintln!("error: --visibility cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --visibility needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --visibility cannot be combined with output flags");
            return 2;
        }
        let entries = match csvx_core::xlsx::xlsx_sheet_visibility(&input) {
            Ok(entries) => entries,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            print!("[");
            for (index, entry) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"state\":{}}}",
                    json_string(&entry.name),
                    json_string(&entry.state)
                );
            }
            println!("]");
        } else {
            for entry in &entries {
                println!("{}\t{}", entry.name, entry.state);
            }
        }
        return 0;
    }

    if row_heights {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
            || column_widths
        {
            eprintln!("error: --heights cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --heights needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --heights cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --heights --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_row_heights(&input, sheet_arg) {
                Ok(heights) => entries.push((sheet_arg.unwrap_or("").to_string(), heights)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, heights)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"rows\":[", json_string(sheet_name));
                for (height_index, height) in heights.iter().enumerate() {
                    if height_index > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"row\":{},\"height\":{},\"custom_height\":{}}}",
                        height.row, height.height, height.custom_height
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else if entries.iter().all(|(_, heights)| heights.is_empty()) {
            println!("no row heights");
        } else {
            for (sheet_name, heights) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for height in heights {
                    println!("{}\t{}", height.row, height.height);
                }
            }
        }
        return 0;
    }

    if column_widths {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
            || merged_ranges
        {
            eprintln!("error: --widths cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --widths needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --widths cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --widths --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_column_widths(&input, sheet_arg) {
                Ok(widths) => entries.push((sheet_arg.unwrap_or("").to_string(), widths)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, widths)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"columns\":[", json_string(sheet_name));
                for (width_index, width) in widths.iter().enumerate() {
                    if width_index > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"column\":{},\"width\":{},\"custom_width\":{}}}",
                        json_string(&width.column),
                        width.width,
                        width.custom_width
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else if entries.iter().all(|(_, widths)| widths.is_empty()) {
            println!("no column widths");
        } else {
            for (sheet_name, widths) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for width in widths {
                    println!("{}\t{}", width.column, width.width);
                }
            }
        }
        return 0;
    }

    if merged_ranges {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
            || show_headers
        {
            eprintln!("error: --merged cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --merged needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --merged cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --merged --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_merged_ranges(&input, sheet_arg) {
                Ok(ranges) => entries.push((sheet_arg.unwrap_or("").to_string(), ranges)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, ranges)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"ranges\":[", json_string(sheet_name));
                for (range_index, range) in ranges.iter().enumerate() {
                    if range_index > 0 {
                        print!(",");
                    }
                    print!("{}", json_string(range));
                }
                print!("]}}");
            }
            println!("]");
        } else if entries.iter().all(|(_, ranges)| ranges.is_empty()) {
            println!("no merged cells");
        } else {
            for (sheet_name, ranges) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for range in ranges {
                    println!("{range}");
                }
            }
        }
        return 0;
    }

    if show_headers {
        if protection
            || validations
            || formulas
            || conditional_formats
            || sheet_view
            || show_formats
        {
            eprintln!("error: --headers cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --headers needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --headers cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --headers --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_header_names(&input, sheet_arg) {
                Ok(headers) => entries.push((sheet_arg.unwrap_or("").to_string(), headers)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, headers)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"headers\":[", json_string(sheet_name));
                for (cell_index, (column, header)) in headers.iter().enumerate() {
                    if cell_index > 0 {
                        print!(",");
                    }
                    print!(
                        "{{\"column\":{},\"name\":{}}}",
                        json_string(column),
                        json_string(header)
                    );
                }
                print!("]}}");
            }
            println!("]");
        } else if entries.iter().all(|(_, headers)| headers.is_empty()) {
            println!("no headers");
        } else {
            for (sheet_name, headers) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for (column, header) in headers {
                    println!("{column}\t{header}");
                }
            }
        }
        return 0;
    }

    if sheet_view {
        if protection || validations || formulas || conditional_formats || show_formats {
            eprintln!("error: --sheet-view cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --sheet-view needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --sheet-view cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --sheet-view --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_sheet_view(&input, sheet_arg) {
                Ok(view) => entries.push((sheet_arg.unwrap_or("").to_string(), view)),
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, view)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"frozen_rows\":{},\"frozen_columns\":{},\"auto_filter\":{},\"active_cell\":{},\"selection_ref\":{}}}",
                    json_string(sheet_name),
                    view.frozen_rows,
                    view.frozen_columns,
                    json_optional(&view.auto_filter),
                    json_optional(&view.active_cell),
                    json_optional(&view.selection_ref),
                );
            }
            println!("]");
        } else {
            for (sheet_name, view) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "frozen_rows={} frozen_columns={} auto_filter={} active_cell={} selection_ref={}",
                    view.frozen_rows,
                    view.frozen_columns,
                    view.auto_filter.as_deref().unwrap_or(""),
                    view.active_cell.as_deref().unwrap_or(""),
                    view.selection_ref.as_deref().unwrap_or("")
                );
            }
        }
        return 0;
    }

    if conditional_formats {
        if protection || validations || formulas || show_formats {
            eprintln!(
                "error: --conditional-formats cannot be combined with other inspection modes"
            );
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --conditional-formats needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --conditional-formats cannot be combined with output flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --conditional-formats --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_conditional_formats(&input, sheet_arg) {
                Ok(found) => {
                    let sheet_name = sheet_arg.unwrap_or("");
                    for rule in found {
                        entries.push((sheet_name.to_string(), rule));
                    }
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if highlight_text {
            let headers = if all_sheets {
                Vec::new()
            } else {
                match csvx_core::xlsx::xlsx_header_names(&input, sheet.as_deref()) {
                    Ok(headers) => headers,
                    Err(error) => {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
            };
            let mut highlights: Vec<String> = Vec::new();
            for (_, rule) in &entries {
                let operator = match rule.operator.as_deref() {
                    Some("greaterThan") => ">",
                    Some("greaterThanOrEqual") => ">=",
                    Some("lessThan") => "<",
                    Some("lessThanOrEqual") => "<=",
                    Some("equal") => "=",
                    Some("notEqual") => "!=",
                    _ => continue,
                };
                let Some(value) = rule.value.as_deref() else {
                    continue;
                };
                let Some(color) = rule.color.as_deref().and_then(color_name) else {
                    continue;
                };
                let letter = rule
                    .range
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphabetic())
                    .collect::<String>();
                let column = headers
                    .iter()
                    .find(|(cell, _)| cell == &letter)
                    .map(|(_, name)| name.as_str())
                    .unwrap_or(&letter);
                if column.is_empty() {
                    continue;
                }
                highlights.push(format!("{column}{operator}{value}:{color}"));
            }
            if formats_json {
                print!("[");
                for (index, item) in highlights.iter().enumerate() {
                    if index > 0 {
                        print!(",");
                    }
                    print!("{}", json_string(item));
                }
                println!("]");
            } else {
                for item in highlights {
                    println!("{item}");
                }
            }
            return 0;
        }

        if formats_json {
            print!("[");
            for (index, (sheet_name, rule)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"range\":{},\"type\":{},\"operator\":{},\"value\":{},\"color\":{}}}",
                    json_string(sheet_name),
                    json_string(&rule.range),
                    json_string(&rule.rule_type),
                    json_optional(&rule.operator),
                    json_optional(&rule.value),
                    json_optional(&rule.color),
                );
            }
            println!("]");
        } else if entries.is_empty() {
            println!("no conditional formats");
        } else {
            for (sheet_name, rule) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "range={} type={} operator={} value={} color={}",
                    rule.range,
                    rule.rule_type,
                    rule.operator.as_deref().unwrap_or(""),
                    rule.value.as_deref().unwrap_or(""),
                    rule.color.as_deref().unwrap_or("")
                );
            }
        }
        return 0;
    }

    if formulas {
        if protection || validations || show_formats {
            eprintln!("error: --formulas cannot be combined with other inspection modes");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --formulas needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --formulas cannot be combined with output/conversion flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --formulas --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            match csvx_core::xlsx::xlsx_formulas(&input, sheet_arg) {
                Ok(found) => {
                    let sheet_name = sheet_arg.unwrap_or("");
                    for cell in found {
                        entries.push((sheet_name.to_string(), cell));
                    }
                }
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, cell)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"cell\":{},\"formula\":{},\"cached_value\":{}}}",
                    json_string(sheet_name),
                    json_string(&cell.cell),
                    json_string(&cell.formula),
                    json_optional(&cell.cached_value),
                );
            }
            println!("]");
        } else if entries.is_empty() {
            println!("no formulas");
        } else {
            for (sheet_name, cell) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "cell={} formula={} cached_value={}",
                    cell.cell,
                    cell.formula,
                    cell.cached_value.as_deref().unwrap_or("")
                );
            }
        }
        return 0;
    }

    if highlight_text && !conditional_formats {
        eprintln!("error: --highlight-text is only valid together with --conditional-formats");
        return 2;
    }

    if validation_checks && !validations {
        eprintln!("error: --checks is only valid together with --validations");
        return 2;
    }

    if workbook_protection {
        if formats_json {
            let detail = match csvx_core::xlsx::xlsx_workbook_protection(&input) {
                Ok(detail) => detail,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            };
            println!(
                "{{\"protected\":{},\"lock_structure\":{},\"lock_windows\":{},\"lock_revision\":{},\"password_protected\":{}}}",
                detail.protected,
                detail.lock_structure,
                detail.lock_windows,
                detail.lock_revision,
                detail.password_protected
            );
        } else {
            let detail = match csvx_core::xlsx::xlsx_workbook_protection(&input) {
                Ok(detail) => detail,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            };
            println!(
                "protected={} lock_structure={} lock_windows={} lock_revision={} password_protected={}",
                detail.protected,
                detail.lock_structure,
                detail.lock_windows,
                detail.lock_revision,
                detail.password_protected
            );
        }
        return 0;
    }
    if read_sheet_format {
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --sheet-format needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --sheet-format cannot be combined with output/conversion flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --sheet-format --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        let mut entries = Vec::new();
        for name in &names {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            let width =
                csvx_core::xlsx::xlsx_default_column_width_for(&input, sheet_arg).unwrap_or(None);
            let height =
                csvx_core::xlsx::xlsx_default_row_height_for(&input, sheet_arg).unwrap_or(None);
            entries.push((sheet_arg.unwrap_or("").to_string(), width, height));
        }
        if formats_json {
            print!("[");
            for (index, (sheet_name, width, height)) in entries.iter().enumerate() {
                if index > 0 {
                    print!(",");
                }
                print!(
                    "{{\"sheet\":{},\"default_col_width\":{},\"default_row_height\":{}}}",
                    json_string(sheet_name),
                    width.map_or("null".to_string(), |value| value.to_string()),
                    height.map_or("null".to_string(), |value| value.to_string())
                );
            }
            println!("]");
        } else {
            for (sheet_name, width, height) in &entries {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "default_col_width={} default_row_height={}",
                    width.map_or("-".to_string(), |value| value.to_string()),
                    height.map_or("-".to_string(), |value| value.to_string())
                );
            }
        }
        return 0;
    }

    if read_custom_props {
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --custom-props needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --custom-props cannot be combined with output/conversion flags");
            return 2;
        }
        let entries = match csvx_core::xlsx::xlsx_custom_properties(&input) {
            Ok(entries) => entries,
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        };
        if formats_json {
            println!(
                "[{}]",
                entries
                    .iter()
                    .map(|(key, value)| format!(
                        "{{\"name\":{},\"value\":{}}}",
                        json_string(key),
                        json_string(value)
                    ))
                    .collect::<Vec<_>>()
                    .join(",")
            );
        } else {
            for (key, value) in &entries {
                println!("{key}={value}");
            }
        }
        return 0;
    }

    if protection || validations {
        if validations {
            if protection || show_formats {
                eprintln!("error: --validations cannot be combined with --protection or --formats");
                return 2;
            }
            let name = input
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
                eprintln!("error: --validations needs an .xlsx/.xlsm input");
                return 2;
            }
            if convert_format.is_some() || out.is_some() {
                eprintln!("error: --validations cannot be combined with output/conversion flags");
                return 2;
            }
            if sheet.is_some() && all_sheets {
                eprintln!("error: --validations --all-sheets cannot be combined with --sheet");
                return 2;
            }
            let names = if all_sheets {
                match csvx_core::xlsx::xlsx_sheet_names(&input) {
                    Ok(names) => names,
                    Err(error) => {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
            } else {
                vec![sheet.clone().unwrap_or_default()]
            };
            let mut entries = Vec::new();
            for name in &names {
                let sheet_arg = (!name.is_empty()).then_some(name.as_str());
                match csvx_core::xlsx::xlsx_data_validations(&input, sheet_arg) {
                    Ok(mut found) => entries.append(&mut found),
                    Err(error) => {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
            }
            if validation_checks {
                let mut rules: Vec<String> = Vec::new();
                for sheet_name in &names {
                    let sheet_arg = (!sheet_name.is_empty()).then_some(sheet_name.as_str());
                    let headers = match csvx_core::xlsx::xlsx_header_names(&input, sheet_arg) {
                        Ok(headers) => headers,
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    };
                    for entry in entries
                        .iter()
                        .filter(|entry| !all_sheets || entry.sheet == sheet_name.as_str())
                    {
                        let header = headers
                            .iter()
                            .find(|(letter, _)| letter == &entry.column)
                            .map(|(_, name)| name.as_str())
                            .unwrap_or(&entry.column);
                        match entry.kind.as_str() {
                            "list" => {
                                if let Some(formula) = entry.formula1.as_deref() {
                                    if let Some(inner) = formula
                                        .trim()
                                        .strip_prefix('"')
                                        .and_then(|text| text.strip_suffix('"'))
                                    {
                                        if !inner.trim().is_empty() {
                                            rules.push(format!("{header} in {inner}"));
                                        }
                                    }
                                }
                            }
                            "whole" | "decimal" => {
                                if let Some(min) = entry.formula1.as_deref() {
                                    rules.push(format!("{header}>={min}"));
                                }
                                if let Some(max) = entry.formula2.as_deref() {
                                    rules.push(format!("{header}<={max}"));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if formats_json {
                    print!("[");
                    for (index, rule) in rules.iter().enumerate() {
                        if index > 0 {
                            print!(",");
                        }
                        print!("{}", json_string(rule));
                    }
                    println!("]");
                } else if rules.is_empty() {
                    println!("no enforceable data validation checks");
                } else {
                    for rule in rules {
                        println!("{rule}");
                    }
                }
                return 0;
            }

            let headers_by_sheet: Vec<(String, Vec<(String, String)>)> = names
                .iter()
                .filter_map(|sheet_name| {
                    let sheet_arg = (!sheet_name.is_empty()).then_some(sheet_name.as_str());
                    csvx_core::xlsx::xlsx_header_names(&input, sheet_arg)
                        .ok()
                        .map(|headers| (sheet_name.clone(), headers))
                })
                .collect();
            let header_for = |sheet: &str, letter: &str| -> Option<String> {
                headers_by_sheet
                    .iter()
                    .find(|(name, _)| name == sheet || name.is_empty())
                    .and_then(|(_, headers)| {
                        headers
                            .iter()
                            .find(|(cell, _)| cell == letter)
                            .map(|(_, header)| header.clone())
                    })
            };
            if formats_json {
                print!("[");
                for (index, entry) in entries.iter().enumerate() {
                    if index > 0 {
                        print!(",");
                    }
                    print!(
                    "{{\"sheet\":{},\"column\":{},\"header\":{},\"range\":{},\"type\":{},\"operator\":{},\"formula1\":{},\"formula2\":{},\"allow_blank\":{},\"prompt_title\":{},\"prompt_message\":{},\"error_title\":{},\"error_message\":{},\"error_style\":{}}}",
                    json_string(&entry.sheet),
                    json_string(&entry.column),
                    json_optional(&header_for(&entry.sheet, &entry.column)),
                    json_string(&entry.range),
                    json_string(&entry.kind),
                    json_string(&entry.operator),
                    json_optional(&projected_validation_bound(&entry.kind, &entry.formula1)),
                    json_optional(&projected_validation_bound(&entry.kind, &entry.formula2)),
                    entry.allow_blank,
                    json_optional(&entry.prompt_title),
                    json_optional(&entry.prompt_message),
                    json_optional(&entry.error_title),
                    json_optional(&entry.error_message),
                    json_optional(&entry.error_style),
                );
                }
                println!("]");
            } else if entries.is_empty() {
                println!("no data validations");
            } else {
                for entry in &entries {
                    if all_sheets {
                        println!("# {}", entry.sheet);
                    }
                    println!(
                    "column={} range={} type={} operator={} formula1={} formula2={} allow_blank={} prompt_title={} error_style={}",
                    header_for(&entry.sheet, &entry.column).unwrap_or_else(|| entry.column.clone()),
                    entry.range,
                    entry.kind,
                    entry.operator,
                    projected_validation_bound(&entry.kind, &entry.formula1)
                        .as_deref()
                        .unwrap_or(""),
                    projected_validation_bound(&entry.kind, &entry.formula2)
                        .as_deref()
                        .unwrap_or(""),
                    entry.allow_blank,
                    entry.prompt_title.as_deref().unwrap_or(""),
                    entry.error_style.as_deref().unwrap_or("")
                );
                }
            }
            return 0;
        }

        if show_formats {
            eprintln!("error: --protection cannot be combined with --formats");
            return 2;
        }
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --protection needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some() || out.is_some() {
            eprintln!("error: --protection cannot be combined with output/conversion flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --protection --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        if formats_json {
            print!("[");
        }
        for (index, name) in names.iter().enumerate() {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            let detail = match csvx_core::xlsx::xlsx_sheet_protection(&input, sheet_arg) {
                Ok(detail) => detail,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            };
            let sheet_name = sheet_arg.unwrap_or("");
            if formats_json {
                if index > 0 {
                    print!(",");
                }
                let locked =
                    csvx_core::xlsx::xlsx_sheet_protection_locked_actions(&input, sheet_arg)
                        .unwrap_or_default();
                let password_hash =
                    csvx_core::xlsx::xlsx_sheet_protection_password_hash(&input, sheet_arg)
                        .unwrap_or_default();
                let hash_field = match password_hash.as_deref() {
                    Some(hash) => json_string(hash),
                    None => "null".to_string(),
                };
                let hash_valid = password_hash
                    .as_deref()
                    .map(csvx_core::xlsx::is_valid_sheet_password_hash)
                    .unwrap_or(false);
                print!(
                    "{{\"sheet\":{},\"protected\":{},\"objects_locked\":{},\"scenarios_locked\":{},\"password_protected\":{},\"password_hash\":{},\"password_hash_valid\":{},\"locked_actions\":[{}],\"supported_actions\":[{}]}}",
                    json_string(sheet_name),
                    detail.protected,
                    detail.objects_locked,
                    detail.scenarios_locked,
                    detail.password_protected,
                    hash_field,
                    hash_valid,
                    locked
                        .iter()
                        .map(|action| json_string(action))
                        .collect::<Vec<_>>()
                        .join(","),
                    csvx_core::xlsx::SHEET_PROTECTION_ACTIONS
                        .iter()
                        .map(|action| json_string(action))
                        .collect::<Vec<_>>()
                        .join(",")
                );
            } else {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                println!(
                    "protected={} objects_locked={} scenarios_locked={} password_protected={}",
                    detail.protected,
                    detail.objects_locked,
                    detail.scenarios_locked,
                    detail.password_protected
                );
            }
        }
        if formats_json {
            println!("]");
        }
        return 0;
    }

    if show_formats {
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !(name.ends_with(".xlsx") || name.ends_with(".xlsm")) {
            eprintln!("error: --formats needs an .xlsx/.xlsm input");
            return 2;
        }
        if convert_format.is_some()
            || out.is_some()
            || highlight.is_some()
            || number_format.is_some()
        {
            eprintln!("error: --formats cannot be combined with output/conversion flags");
            return 2;
        }
        if sheet.is_some() && all_sheets {
            eprintln!("error: --formats --all-sheets cannot be combined with --sheet");
            return 2;
        }
        let names = if all_sheets {
            match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            }
        } else {
            vec![sheet.clone().unwrap_or_default()]
        };
        if formats_json {
            print!("[");
        }
        for (sheet_index, name) in names.iter().enumerate() {
            let sheet_arg = (!name.is_empty()).then_some(name.as_str());
            let columns = match csvx_core::xlsx::xlsx_column_formats(&input, sheet_arg) {
                Ok(columns) => columns,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            };
            let sheet_name = sheet_arg.unwrap_or("");
            if formats_json {
                if sheet_index > 0 {
                    print!(",");
                }
                print!("{{\"sheet\":{},\"columns\":[", json_string(sheet_name));
                for (index, (column, format)) in columns.iter().enumerate() {
                    if index > 0 {
                        print!(", ");
                    }
                    let custom =
                        matches!(format, Some(csvx_core::layout::NumberFormat::Custom { .. }));
                    let code = format
                        .as_ref()
                        .map(|format| format.name())
                        .unwrap_or_else(|| "plain".into());
                    print!(
                        "{{\"name\":{},\"format\":{},\"custom\":{},\"column_index\":{}}}",
                        json_string(column),
                        json_string(&code),
                        custom,
                        index
                    );
                }
                print!("]}}");
            } else {
                if all_sheets {
                    println!("# {sheet_name}");
                }
                for (column, format) in columns {
                    let code = format
                        .map(|format| format.name())
                        .unwrap_or_else(|| "plain".into());
                    println!("{column}\t{code}");
                }
            }
        }
        if formats_json {
            println!("]");
        }
        return 0;
    }

    if let Some(target) = convert_format {
        let Some(out) = out else {
            eprintln!("error: --format needs --out <path>");
            return 2;
        };
        if input.is_dir() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: directory input is only supported with --format xlsx");
                return 2;
            }
            if sheet.is_some() {
                eprintln!("error: --sheet cannot be used with directory input");
                return 2;
            }
            if let Err(code) = check_output(Some(&input), &out) {
                return code;
            }
            if let Err(code) = refuse_existing_output(&out, overwrite) {
                return code;
            }
            let output_abs = out.canonicalize().unwrap_or_else(|_| out.clone());
            let entries = match std::fs::read_dir(&input) {
                Ok(entries) => entries,
                Err(e) => {
                    eprintln!("error: cannot read {}: {e}", input.display());
                    return 2;
                }
            };
            let mut files = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file()
                    && path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
                {
                    let absolute = path.canonicalize().unwrap_or_else(|_| path.clone());
                    if absolute != output_abs {
                        files.push(path);
                    }
                }
            }
            if files.is_empty() {
                eprintln!("error: directory has no .csv files");
                return 2;
            }
            files.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
            let mut sheets = Vec::new();
            for file in &files {
                let delimiter = match parse_delimiter(&delim, file) {
                    Ok(delimiter) => delimiter,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                };
                match csvx_core::xlsx::read_csv_sheet(file, delimiter) {
                    Ok(sheet) => sheets.push(sheet),
                    Err(e) => {
                        eprintln!("error: {}: {e}", file.display());
                        return 1;
                    }
                }
            }
            let widths = match column_width.as_deref() {
                Some(text) => match parse_column_widths(text) {
                    Ok(widths) => widths,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                },
                None => Vec::new(),
            };
            let raw_format_text = number_format_raw.as_deref().or(number_format.as_deref());
            let raw_format = number_format_raw.is_some();
            let column_formats = match raw_format_text {
                Some(text) => match parse_column_formats(text, raw_format) {
                    Ok(formats) => formats,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                },
                None => Vec::new(),
            };
            let rules = match highlight.as_deref() {
                Some(text) => match parse_highlight_rules(text) {
                    Ok(rules) => rules,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                },
                None => Vec::new(),
            };
            let mut validations = match data_validation.as_deref() {
                Some(text) => match parse_data_validations(text) {
                    Ok(validations) => validations,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                },
                None => Vec::new(),
            };
            if let Some(text) = data_validation_formula.as_deref() {
                match parse_validation_formulas(text) {
                    Ok(formulas) => {
                        for formula in formulas {
                            if validations.iter().any(|v| v.column == formula.column) {
                                eprintln!(
                                    "error: data validation column {:?} is repeated",
                                    formula.column
                                );
                                return 2;
                            }
                            validations.push(formula);
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            if let Some(text) = data_validation_whole.as_deref() {
                match merge_numeric_validations(
                    &mut validations,
                    text,
                    csvx_core::xlsx::NumericKind::Whole,
                    "--data-validation-whole",
                ) {
                    Ok(()) => {}
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            if let Some(text) = data_validation_decimal.as_deref() {
                match merge_numeric_validations(
                    &mut validations,
                    text,
                    csvx_core::xlsx::NumericKind::Decimal,
                    "--data-validation-decimal",
                ) {
                    Ok(()) => {}
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            if let Some(text) = data_validation_range.as_deref() {
                match merge_validation_ranges(&mut validations, text) {
                    Ok(()) => {}
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            if let Some(text) = data_validation_date.as_deref() {
                match merge_numeric_validations(
                    &mut validations,
                    text,
                    csvx_core::xlsx::NumericKind::Date,
                    "--data-validation-date",
                ) {
                    Ok(()) => {}
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            if let Some(text) = data_validation_time.as_deref() {
                match merge_numeric_validations(
                    &mut validations,
                    text,
                    csvx_core::xlsx::NumericKind::Time,
                    "--data-validation-time",
                ) {
                    Ok(()) => {}
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            let validation_prompts = match data_validation_prompt.as_deref() {
                Some(text) => match parse_validation_prompts(text) {
                    Ok(prompts) => prompts,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                },
                None => Vec::new(),
            };
            for (column, title, message) in validation_prompts {
                let Some(validation) = validations
                    .iter_mut()
                    .find(|validation| validation.column == column)
                else {
                    eprintln!("error: data validation prompt column {column:?} has no validation");
                    return 2;
                };
                validation.prompt_title = (!title.is_empty()).then_some(title);
                validation.prompt_message = (!message.is_empty()).then_some(message);
            }
            let validation_errors = match data_validation_error.as_deref() {
                Some(text) => match parse_validation_prompts(text) {
                    Ok(errors) => errors,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                },
                None => Vec::new(),
            };
            for (column, title, message) in validation_errors {
                let Some(validation) = validations
                    .iter_mut()
                    .find(|validation| validation.column == column)
                else {
                    eprintln!("error: data validation error column {column:?} has no validation");
                    return 2;
                };
                validation.error_title = (!title.is_empty()).then_some(title);
                validation.error_message = (!message.is_empty()).then_some(message);
            }
            if let Some(text) = data_validation_error_style.as_deref() {
                match parse_validation_error_styles(text) {
                    Ok(styles) => {
                        for (column, style) in styles {
                            let Some(validation) =
                                validations.iter_mut().find(|v| v.column == column)
                            else {
                                eprintln!(
                                    "error: data validation error style column {column:?} has no validation"
                                );
                                return 2;
                            };
                            validation.error_style = Some(style);
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                }
            }
            if data_validation_blank {
                for validation in &mut validations {
                    validation.allow_blank = true;
                }
            }
            let per_sheet = if widths.is_empty() {
                Vec::new()
            } else {
                vec![widths; sheets.len()]
            };
            let per_sheet_formats: Vec<Vec<csvx_core::layout::NumberFormat>> =
                if column_formats.is_empty() {
                    Vec::new()
                } else {
                    let mut mapped = Vec::new();
                    for sheet in &sheets {
                        let mut row = Vec::new();
                        for header in &sheet.headers {
                            row.push(
                                column_formats
                                    .iter()
                                    .find(|(column, _)| column == header)
                                    .map(|(_, format)| format.clone())
                                    .unwrap_or(csvx_core::layout::NumberFormat::Plain),
                            );
                        }
                        mapped.push(row);
                    }
                    mapped
                };
            let result =
                if !per_sheet_formats.is_empty() || !rules.is_empty() || !validations.is_empty() {
                    csvx_core::xlsx::write_sheets_with_formats_widths_and_protection(
                        &out,
                        &sheets,
                        &per_sheet_formats,
                        &per_sheet,
                        !no_freeze,
                        !no_auto_filter,
                        protect_sheet
                            || protect_password.is_some()
                            || !protect_objects
                            || !protect_scenarios,
                        protect_password.as_deref(),
                        protect_objects,
                        protect_scenarios,
                        &rules,
                        &validations,
                    )
                } else if protect_password.is_some() || !protect_objects || !protect_scenarios {
                    csvx_core::xlsx::write_sheets_with_options_and_password(
                        &out,
                        &sheets,
                        &per_sheet,
                        !no_freeze,
                        !no_auto_filter,
                        protect_password.as_deref(),
                        protect_objects,
                        protect_scenarios,
                    )
                } else if !per_sheet.is_empty() {
                    csvx_core::xlsx::write_sheets_with_widths_and_options(
                        &out,
                        &sheets,
                        &per_sheet,
                        !no_freeze,
                        !no_auto_filter,
                    )
                } else if no_freeze || no_auto_filter {
                    csvx_core::xlsx::write_sheets_with_options(
                        &out,
                        &sheets,
                        !no_freeze,
                        !no_auto_filter,
                    )
                } else {
                    csvx_core::xlsx::write_sheets(&out, &sheets)
                };
            return match result {
                Ok(()) => {
                    if !quiet {
                        println!(
                            "✓ converted {} sheets from {} → {}",
                            sheets.len(),
                            input.display(),
                            out.display()
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    1
                }
            };
        }
        let rules = match highlight.as_deref() {
            Some(_text) if !target.eq_ignore_ascii_case("xlsx") => {
                eprintln!("error: --highlight is only valid with --format xlsx");
                return 2;
            }
            Some(text) => match parse_highlight_rules(text) {
                Ok(rules) => rules,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            None => Vec::new(),
        };
        let raw_format_text = number_format_raw.as_deref().or(number_format.as_deref());
        let raw_format = number_format_raw.is_some();
        let column_formats = match raw_format_text {
            Some(_) if !target.eq_ignore_ascii_case("xlsx") => {
                eprintln!("error: --number-format is only valid with --format xlsx");
                return 2;
            }
            Some(text) => match parse_column_formats(text, raw_format) {
                Ok(formats) => formats,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            None => Vec::new(),
        };
        let mut data_validations = match data_validation.as_deref() {
            Some(_) if !target.eq_ignore_ascii_case("xlsx") => {
                eprintln!("error: --data-validation is only valid with --format xlsx");
                return 2;
            }
            Some(text) => match parse_data_validations(text) {
                Ok(validations) => validations,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            None => Vec::new(),
        };
        if let Some(password) = protect_password.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --protect-sheet-password is only valid with --format xlsx");
                return 2;
            }
            if password.is_empty()
                || password.len() > 15
                || !password.is_ascii()
                || password
                    .chars()
                    .any(|character| !character.is_ascii_graphic())
            {
                eprintln!("error: sheet password must be 1-15 ASCII letters or symbols");
                return 2;
            }
        }
        let protect_sheet =
            protect_sheet || protect_password.is_some() || !protect_objects || !protect_scenarios;
        let column_widths = match column_width.as_deref() {
            Some(_) if !target.eq_ignore_ascii_case("xlsx") => {
                eprintln!("error: --col-width is only valid with --format xlsx");
                return 2;
            }
            Some(text) => match parse_column_widths(text) {
                Ok(widths) => widths,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            None => Vec::new(),
        };
        if let Some(text) = data_validation_formula.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --data-validation-formula is only valid with --format xlsx");
                return 2;
            }
            match parse_validation_formulas(text) {
                Ok(formulas) => {
                    for formula in formulas {
                        if data_validations.iter().any(|v| v.column == formula.column) {
                            eprintln!(
                                "error: data validation column {:?} is repeated",
                                formula.column
                            );
                            return 2;
                        }
                        data_validations.push(formula);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        }
        if let Some(text) = data_validation_whole.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --data-validation-whole is only valid with --format xlsx");
                return 2;
            }
            match merge_numeric_validations(
                &mut data_validations,
                text,
                csvx_core::xlsx::NumericKind::Whole,
                "--data-validation-whole",
            ) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        }
        if let Some(text) = data_validation_decimal.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --data-validation-decimal is only valid with --format xlsx");
                return 2;
            }
            match merge_numeric_validations(
                &mut data_validations,
                text,
                csvx_core::xlsx::NumericKind::Decimal,
                "--data-validation-decimal",
            ) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        }
        if let Some(text) = data_validation_range.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --data-validation-range is only valid with --format xlsx");
                return 2;
            }
            match merge_validation_ranges(&mut data_validations, text) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        }
        if let Some(text) = data_validation_date.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --data-validation-date is only valid with --format xlsx");
                return 2;
            }
            match merge_numeric_validations(
                &mut data_validations,
                text,
                csvx_core::xlsx::NumericKind::Date,
                "--data-validation-date",
            ) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        }
        if let Some(text) = data_validation_time.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --data-validation-time is only valid with --format xlsx");
                return 2;
            }
            match merge_numeric_validations(
                &mut data_validations,
                text,
                csvx_core::xlsx::NumericKind::Time,
                "--data-validation-time",
            ) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        }
        let validation_prompts = match data_validation_prompt.as_deref() {
            Some(_) if !target.eq_ignore_ascii_case("xlsx") => {
                eprintln!("error: --data-validation-prompt is only valid with --format xlsx");
                return 2;
            }
            Some(text) => match parse_validation_prompts(text) {
                Ok(prompts) => prompts,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            None => Vec::new(),
        };
        for (column, title, message) in validation_prompts {
            let Some(validation) = data_validations
                .iter_mut()
                .find(|validation| validation.column == column)
            else {
                eprintln!("error: data validation prompt column {column:?} has no validation");
                return 2;
            };
            validation.prompt_title = (!title.is_empty()).then_some(title);
            validation.prompt_message = (!message.is_empty()).then_some(message);
        }
        let validation_errors = match data_validation_error.as_deref() {
            Some(_) if !target.eq_ignore_ascii_case("xlsx") => {
                eprintln!("error: --data-validation-error is only valid with --format xlsx");
                return 2;
            }
            Some(text) => match parse_validation_prompts(text) {
                Ok(errors) => errors,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
            None => Vec::new(),
        };
        if let Some(text) = data_validation_error_style.as_deref() {
            if !target.eq_ignore_ascii_case("xlsx") {
                eprintln!("error: --data-validation-error-style is only valid with --format xlsx");
                return 2;
            }
            match parse_validation_error_styles(text) {
                Ok(styles) => {
                    for (column, style) in styles {
                        let Some(validation) =
                            data_validations.iter_mut().find(|v| v.column == column)
                        else {
                            eprintln!(
                                "error: data validation error style column {column:?} has no validation"
                            );
                            return 2;
                        };
                        validation.error_style = Some(style);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        }
        if data_validation_blank
            && !data_validations.is_empty()
            && !target.eq_ignore_ascii_case("xlsx")
        {
            eprintln!("error: --data-validation-blank is only valid with --format xlsx");
            return 2;
        }
        if data_validation_blank {
            for validation in &mut data_validations {
                validation.allow_blank = true;
            }
        }
        for (column, title, message) in validation_errors {
            let Some(validation) = data_validations
                .iter_mut()
                .find(|validation| validation.column == column)
            else {
                eprintln!("error: data validation error column {column:?} has no validation");
                return 2;
            };
            validation.error_title = (!title.is_empty()).then_some(title);
            validation.error_message = (!message.is_empty()).then_some(message);
        }
        if protect_sheet && !target.eq_ignore_ascii_case("xlsx") {
            eprintln!("error: --protect-sheet is only valid with --format xlsx");
            return 2;
        }
        let input_name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if input_name.ends_with(".xls") || input_name.ends_with(".xlsb") {
            eprintln!(
                "error: legacy Excel format .xls/.xlsb is not supported; save it as .xlsx first"
            );
            return 2;
        }
        let is_xlsx = input_name.ends_with(".xlsx") || input_name.ends_with(".xlsm");
        if sheet.is_some() && (!is_xlsx || !target.eq_ignore_ascii_case("csv")) {
            eprintln!("error: --sheet is only valid for xlsx input converted to csv");
            return 2;
        }
        if all_sheets {
            if !is_xlsx {
                eprintln!("error: --all-sheets needs an .xlsx/.xlsm input");
                return 2;
            }
            if !target.eq_ignore_ascii_case("csv") {
                eprintln!("error: --all-sheets only supports --format csv");
                return 2;
            }
            if sheet.is_some() {
                eprintln!("error: --all-sheets cannot be combined with --sheet");
                return 2;
            }
            if highlight.is_some() {
                eprintln!("error: --all-sheets cannot be combined with --highlight");
                return 2;
            }
            if out.exists() && !out.is_dir() {
                eprintln!(
                    "error: --all-sheets needs an output directory: {}",
                    out.display()
                );
                return 2;
            }
            if let Err(error) = std::fs::create_dir_all(&out) {
                eprintln!("error: cannot create {}: {error}", out.display());
                return 2;
            }
            let names = match csvx_core::xlsx::xlsx_sheet_names(&input) {
                Ok(names) => names,
                Err(error) => {
                    eprintln!("error: {error}");
                    return 1;
                }
            };
            let mut used = std::collections::BTreeMap::<String, usize>::new();
            for name in names {
                let base = safe_sheet_file_name(&name);
                let count = used.entry(base.clone()).or_insert(0);
                *count += 1;
                let file_name = if *count == 1 {
                    format!("{base}.csv")
                } else {
                    format!("{base}-{count}.csv")
                };
                let target = out.join(file_name);
                // 目录规则（与 `extract` 同一决定）：目录可以已存在，**里面同名 csv 默认拒绝**；
                // `--overwrite` 才替换（引擎会直接覆盖，所以要在写之前拦）。
                if let Err(code) = refuse_existing_output(&target, overwrite) {
                    return code;
                }
                if let Err(error) = csvx_core::xlsx::read_xlsx_to_csv(&input, &target, Some(&name))
                {
                    eprintln!("error: sheet {name:?}: {error}");
                    return 1;
                }
                if !quiet {
                    println!("✓ {} → {}", name, target.display());
                }
            }
            return 0;
        }
        if is_xlsx {
            if !target.eq_ignore_ascii_case("csv") {
                eprintln!("error: xlsx input can only be converted to csv; use --format csv");
                return 2;
            }
            if let Err(code) = check_output(Some(&input), &out) {
                return code;
            }
            if let Err(code) = refuse_existing_output(&out, overwrite) {
                return code;
            }
            return match csvx_core::xlsx::read_xlsx_to_csv(&input, &out, sheet.as_deref()) {
                Ok(()) => {
                    if !quiet {
                        println!(
                            "✓ converted {} → {} (xlsx → csv)",
                            input.display(),
                            out.display()
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    1
                }
            };
        }
        // A TSV/Parquet/NDJSON source has its own delimiter; validating a CSV header
        // with the CSV default would reject a perfectly good TSV before conversion.
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let delimiter = if name.ends_with(".tsv") {
            csvx_core::types::Delimiter::Tab
        } else if name.ends_with(".parquet")
            || name.ends_with(".ndjson")
            || name.ends_with(".jsonl")
            || name.ends_with(".json")
        {
            csvx_core::types::Delimiter::Comma
        } else {
            match parse_delimiter(&delim, &input) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            }
        };
        if let Err(code) = check_output(Some(&input), &out) {
            return code;
        }
        if let Err(code) = refuse_existing_output(&out, overwrite) {
            return code;
        }
        let (tx, rx) = mpsc::channel();
        let reporter = spawn_reporter("convert", rx, true);
        let xlsx_options = no_freeze
            || no_auto_filter
            || !column_formats.is_empty()
            || !rules.is_empty()
            || !data_validations.is_empty()
            || protect_sheet
            || protect_password.is_some()
            // Workbook protection is written by the option-aware writer.
            || !set_workbook_protection.is_empty()
            || workbook_password_hash.is_some()
            || !column_widths.is_empty();
        let doc_properties = if title.is_some() || author.is_some() {
            if target != "xlsx" {
                eprintln!("error: --title/--author need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --title/--author apply to single-file xlsx exports");
                return 2;
            }
            Some(csvx_core::xlsx::CoreProperties {
                title: title.clone(),
                creator: author.clone(),
                created: None,
                modified: None,
            })
        } else {
            None
        };

        let merge_ranges = if merges.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --merge needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --merge applies to single-file xlsx exports");
                return 2;
            }
            Some(merges.clone())
        };

        let hidden_sheets = if hide_sheets.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --hide-sheet needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --hide-sheet applies to single-file xlsx exports");
                return 2;
            }
            Some(hide_sheets.clone())
        };

        let print_area_value = if let Some(area) = print_area.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --print-area needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --print-area applies to single-file xlsx exports");
                return 2;
            }
            Some(area.clone())
        } else {
            None
        };

        let page_setup_value = if orientation.is_some()
            || paper_size.is_some()
            || fit_to_width.is_some()
            || fit_to_height.is_some()
            || scale.is_some()
        {
            if target != "xlsx" {
                eprintln!(
                    "error: --orientation/--paper-size/--fit-to-*/--scale need an xlsx output"
                );
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: page setup flags apply to single-file xlsx exports");
                return 2;
            }
            Some(csvx_core::xlsx::PageSetupInfo {
                orientation: orientation.clone(),
                paper_size,
                fit_to_width,
                fit_to_height,
                scale,
            })
        } else {
            None
        };

        let margins_value = if margin_left.is_some()
            || margin_right.is_some()
            || margin_top.is_some()
            || margin_bottom.is_some()
            || margin_header.is_some()
            || margin_footer.is_some()
        {
            if target != "xlsx" {
                eprintln!("error: --margin-* flags need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --margin-* flags apply to single-file xlsx exports");
                return 2;
            }
            Some(csvx_core::xlsx::PageMargins {
                left: margin_left.unwrap_or(0.7),
                right: margin_right.unwrap_or(0.7),
                top: margin_top.unwrap_or(0.75),
                bottom: margin_bottom.unwrap_or(0.75),
                header: margin_header.unwrap_or(0.3),
                footer: margin_footer.unwrap_or(0.3),
            })
        } else {
            None
        };

        let header_footer_value = if header_text.is_some() || footer_text.is_some() {
            if target != "xlsx" {
                eprintln!("error: --header/--footer need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --header/--footer apply to single-file xlsx exports");
                return 2;
            }
            Some(csvx_core::xlsx::HeaderFooterInfo {
                odd_header: header_text.clone(),
                odd_footer: footer_text.clone(),
                even_header: None,
                even_footer: None,
                first_header: None,
                first_footer: None,
            })
        } else {
            None
        };

        let outline_groups_value = if outline_rows.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --outline-row needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --outline-row applies to single-file xlsx exports");
                return 2;
            }
            let mut groups = Vec::new();
            for spec in &outline_rows {
                let parts: Vec<&str> = spec.split(':').collect();
                if parts.len() < 2 || parts.len() > 4 {
                    eprintln!("error: --outline-row wants ROW:LEVEL[:hidden[:collapsed]]");
                    return 2;
                }
                let level = match parts[1].parse::<u8>() {
                    Ok(level) if (1..=7).contains(&level) => level,
                    _ => {
                        eprintln!("error: --outline-row level must be 1-7");
                        return 2;
                    }
                };
                let hidden = parts.get(2).map(|v| *v == "hidden").unwrap_or(false);
                let collapsed = parts.get(3).map(|v| *v == "collapsed").unwrap_or(false);
                groups.push(csvx_core::xlsx::OutlineGroup {
                    index: parts[0].to_string(),
                    level,
                    hidden,
                    collapsed,
                });
            }
            Some(groups)
        };

        let tab_color_value = if tab_color.is_some() {
            if target != "xlsx" {
                eprintln!("error: --tab-color needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --tab-color applies to single-file xlsx exports");
                return 2;
            }
            Some(tab_color.clone().unwrap_or_default())
        } else {
            None
        };

        let comment_values = if comment_specs.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --comment needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --comment applies to single-file xlsx exports");
                return 2;
            }
            let mut pairs = Vec::new();
            for spec in &comment_specs {
                let Some((cell, text)) = spec.split_once('=') else {
                    eprintln!("error: --comment wants CELL=TEXT");
                    return 2;
                };
                let valid = !cell.is_empty()
                    && cell
                        .chars()
                        .next()
                        .map(|ch| ch.is_ascii_uppercase())
                        .unwrap_or(false)
                    && cell
                        .chars()
                        .all(|ch| ch.is_ascii_digit() || ch.is_ascii_uppercase());
                if !valid {
                    eprintln!("error: --comment cell must look like A1");
                    return 2;
                }
                pairs.push((cell.to_string(), text.to_string()));
            }
            Some(pairs)
        };

        let link_values = if link_specs.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --link needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --link applies to single-file xlsx exports");
                return 2;
            }
            let mut pairs = Vec::new();
            for spec in &link_specs {
                let Some((cell, target)) = spec.split_once('=') else {
                    eprintln!("error: --link wants CELL=URL");
                    return 2;
                };
                let valid = !cell.is_empty()
                    && cell
                        .chars()
                        .next()
                        .map(|ch| ch.is_ascii_uppercase())
                        .unwrap_or(false)
                    && cell
                        .chars()
                        .all(|ch| ch.is_ascii_digit() || ch.is_ascii_uppercase());
                if !valid || target.is_empty() {
                    eprintln!("error: --link cell must look like A1 and URL must not be empty");
                    return 2;
                }
                pairs.push((cell.to_string(), target.to_string()));
            }
            Some(pairs)
        };

        let chart_spec = if chart_kind.is_some()
            || chart_title.is_some()
            || chart_categories.is_some()
            || !chart_series.is_empty()
        {
            if target != "xlsx" {
                eprintln!("error: chart flags need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: chart flags apply to single-file xlsx exports");
                return 2;
            }
            let Some(categories) = chart_categories.clone() else {
                eprintln!("error: chart flags need --chart-categories");
                return 2;
            };
            if chart_series.is_empty() {
                eprintln!("error: chart flags need at least one --chart-series");
                return 2;
            }
            Some(csvx_core::xlsx::ChartSpec {
                title: chart_title.clone().unwrap_or_else(|| "Chart".to_string()),
                kind: chart_kind.clone().unwrap_or_else(|| "bar".to_string()),
                categories,
                series: chart_series.clone(),
            })
        } else {
            None
        };

        let hidden_values = if hide_rows.is_empty() && hide_columns.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --hide-row/--hide-column need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --hide-row/--hide-column apply to single-file xlsx exports");
                return 2;
            }
            Some((hide_rows.clone(), hide_columns.clone()))
        };

        let theme_value = if theme_accent.is_some() || theme_font.is_some() {
            if target != "xlsx" {
                eprintln!("error: --theme-accent/--theme-font need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: theme export flags apply to single-file xlsx exports");
                return 2;
            }
            Some(csvx_core::xlsx::ThemeInfo {
                name: "csvx".to_string(),
                colors: theme_accent
                    .as_ref()
                    .map(|rgb| {
                        vec![csvx_core::xlsx::ThemeColor {
                            slot: "accent1".to_string(),
                            rgb: rgb.clone(),
                        }]
                    })
                    .unwrap_or_default(),
                major_font: theme_font.clone(),
                minor_font: theme_font.clone(),
            })
        } else {
            None
        };

        if !chart_label_italics.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-italic needs an xlsx output");
            return 2;
        }
        if !chart_label_italics.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-italic applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_bolds.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-bold needs an xlsx output");
            return 2;
        }
        if !chart_label_bolds.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-bold applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_baselines.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-baseline needs an xlsx output");
            return 2;
        }
        if !chart_label_baselines.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-baseline applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_strikes.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-strike needs an xlsx output");
            return 2;
        }
        if !chart_label_strikes.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-strike applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_underlines.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-underline needs an xlsx output");
            return 2;
        }
        if !chart_label_underlines.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-underline applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_char_spacings.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-char-spacing needs an xlsx output");
            return 2;
        }
        if !chart_label_char_spacings.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-char-spacing applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_spacings.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-spacing needs an xlsx output");
            return 2;
        }
        if !chart_label_spacings.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-spacing applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_aligns.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-align needs an xlsx output");
            return 2;
        }
        if !chart_label_aligns.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-align applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_anchors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-anchor needs an xlsx output");
            return 2;
        }
        if !chart_label_anchors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-anchor applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_wraps.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-wrap needs an xlsx output");
            return 2;
        }
        if !chart_label_wraps.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-wrap applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_rotations.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-rotation needs an xlsx output");
            return 2;
        }
        if !chart_label_rotations.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-rotation applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_alphas.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-alpha needs an xlsx output");
            return 2;
        }
        if !chart_label_alphas.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-alpha applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_text_alphas.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-text-alpha needs an xlsx output");
            return 2;
        }
        if !chart_label_text_alphas.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-text-alpha applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_dashes.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-dash needs an xlsx output");
            return 2;
        }
        if !chart_label_dashes.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-dash applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_widths.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-width needs an xlsx output");
            return 2;
        }
        if !chart_label_widths.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-width applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_fills.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-fill needs an xlsx output");
            return 2;
        }
        if !chart_label_fills.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-fill applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_borders.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-border needs an xlsx output");
            return 2;
        }
        if !chart_label_borders.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-border applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_sizes.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-size needs an xlsx output");
            return 2;
        }
        if !chart_label_sizes.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-size applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_fonts.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-font needs an xlsx output");
            return 2;
        }
        if !chart_label_fonts.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-font applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_values.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-value needs an xlsx output");
            return 2;
        }
        if !chart_label_values.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-value applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_bubbles.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-bubble needs an xlsx output");
            return 2;
        }
        if !chart_label_bubbles.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-bubble applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_percents.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-percent needs an xlsx output");
            return 2;
        }
        if !chart_label_percents.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-percent applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_category_names.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-category-name needs an xlsx output");
            return 2;
        }
        if !chart_label_category_names.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-category-name applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_series_names.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-series-name needs an xlsx output");
            return 2;
        }
        if !chart_label_series_names.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-series-name applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_legend_keys.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-legend-key needs an xlsx output");
            return 2;
        }
        if !chart_label_legend_keys.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-legend-key applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_leaders.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-leaders needs an xlsx output");
            return 2;
        }
        if !chart_label_leaders.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-leaders applies to single-file xlsx exports");
            return 2;
        }

        if !chart_title_borders.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-title-border needs an xlsx output");
            return 2;
        }
        if !chart_title_borders.is_empty() && input.is_dir() {
            eprintln!("error: --chart-title-border applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_separators.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-separator needs an xlsx output");
            return 2;
        }
        if !chart_label_separators.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-separator applies to single-file xlsx exports");
            return 2;
        }

        if !chart_title_fonts.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-title-font needs an xlsx output");
            return 2;
        }
        if !chart_title_fonts.is_empty() && input.is_dir() {
            eprintln!("error: --chart-title-font applies to single-file xlsx exports");
            return 2;
        }

        if !chart_title_sizes.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-title-size needs an xlsx output");
            return 2;
        }
        if !chart_title_sizes.is_empty() && input.is_dir() {
            eprintln!("error: --chart-title-size applies to single-file xlsx exports");
            return 2;
        }

        if !chart_legend_fonts.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-legend-font needs an xlsx output");
            return 2;
        }
        if !chart_legend_fonts.is_empty() && input.is_dir() {
            eprintln!("error: --chart-legend-font applies to single-file xlsx exports");
            return 2;
        }

        if !chart_legend_sizes.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-legend-size needs an xlsx output");
            return 2;
        }
        if !chart_legend_sizes.is_empty() && input.is_dir() {
            eprintln!("error: --chart-legend-size applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_formats.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-format needs an xlsx output");
            return 2;
        }
        if !chart_label_formats.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-format applies to single-file xlsx exports");
            return 2;
        }

        if !chart_axis_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-axis-color needs an xlsx output");
            return 2;
        }
        if !chart_axis_colors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-axis-color applies to single-file xlsx exports");
            return 2;
        }

        if !chart_title_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-title-color needs an xlsx output");
            return 2;
        }
        if !chart_title_colors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-title-color applies to single-file xlsx exports");
            return 2;
        }

        if !chart_legend_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-legend-color needs an xlsx output");
            return 2;
        }
        if !chart_legend_colors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-legend-color applies to single-file xlsx exports");
            return 2;
        }

        if !check_text_edges.is_empty() && target != "xlsx" {
            eprintln!("error: --check-text-edge needs an xlsx output");
            return 2;
        }
        if !check_text_edges.is_empty() && input.is_dir() {
            eprintln!("error: --check-text-edge applies to single-file xlsx exports");
            return 2;
        }

        if !chart_area_borders.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-area-border needs an xlsx output");
            return 2;
        }
        if !chart_area_borders.is_empty() && input.is_dir() {
            eprintln!("error: --chart-area-border applies to single-file xlsx exports");
            return 2;
        }

        if !chart_error_bars.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-error-bars needs an xlsx output");
            return 2;
        }
        if !chart_error_bars.is_empty() && input.is_dir() {
            eprintln!("error: --chart-error-bars applies to single-file xlsx exports");
            return 2;
        }

        if !chart_plot_borders.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-plot-border needs an xlsx output");
            return 2;
        }
        if !chart_plot_borders.is_empty() && input.is_dir() {
            eprintln!("error: --chart-plot-border applies to single-file xlsx exports");
            return 2;
        }

        if !chart_label_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-color needs an xlsx output");
            return 2;
        }
        if !chart_label_colors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-color applies to single-file xlsx exports");
            return 2;
        }

        if !chart_grid_dashes.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-grid-dash needs an xlsx output");
            return 2;
        }
        if !chart_grid_dashes.is_empty() && input.is_dir() {
            eprintln!("error: --chart-grid-dash applies to single-file xlsx exports");
            return 2;
        }

        if !chart_grid_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-grid-color needs an xlsx output");
            return 2;
        }
        if !chart_grid_colors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-grid-color applies to single-file xlsx exports");
            return 2;
        }

        if !chart_crosses.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-crosses needs an xlsx output");
            return 2;
        }
        if !chart_crosses.is_empty() && input.is_dir() {
            eprintln!("error: --chart-crosses applies to single-file xlsx exports");
            return 2;
        }

        if clear_breaks && target != "xlsx" {
            eprintln!("error: --clear-breaks needs an xlsx output");
            return 2;
        }
        if clear_breaks && input.is_dir() {
            eprintln!("error: --clear-breaks applies to single-file xlsx exports");
            return 2;
        }

        if sparkline_kind.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-type needs an xlsx output");
            return 2;
        }
        if sparkline_kind.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-type applies to single-file xlsx exports");
            return 2;
        }
        if !remove_sparklines.is_empty() && target != "xlsx" {
            eprintln!("error: --remove-sparkline needs an xlsx output");
            return 2;
        }
        if !remove_sparklines.is_empty() && input.is_dir() {
            eprintln!("error: --remove-sparkline applies to single-file xlsx exports");
            return 2;
        }
        if !retarget_sparklines.is_empty() && target != "xlsx" {
            eprintln!("error: --retarget-sparkline needs an xlsx output");
            return 2;
        }
        if !retarget_sparklines.is_empty() && input.is_dir() {
            eprintln!("error: --retarget-sparkline applies to single-file xlsx exports");
            return 2;
        }
        if clear_sparkline_colors && target != "xlsx" {
            eprintln!("error: --clear-sparkline-colors needs an xlsx output");
            return 2;
        }
        if clear_sparkline_colors && input.is_dir() {
            eprintln!("error: --clear-sparkline-colors applies to single-file xlsx exports");
            return 2;
        }
        if clear_sparkline_options && target != "xlsx" {
            eprintln!("error: --clear-sparkline-options needs an xlsx output");
            return 2;
        }
        if clear_sparkline_options && input.is_dir() {
            eprintln!("error: --clear-sparkline-options applies to single-file xlsx exports");
            return 2;
        }
        if (freeze_rows.is_some() || freeze_cols.is_some()) && freeze_panes.is_some() {
            eprintln!("error: --freeze-rows/--freeze-cols cannot be combined with --freeze-panes");
            return 2;
        }
        if freeze_rows.is_some() && freeze_cols.is_some() {
            eprintln!("error: --freeze-rows and --freeze-cols cannot be combined");
            return 2;
        }
        if freeze_panes.is_some() && target != "xlsx" {
            eprintln!("error: --freeze-panes needs an xlsx output");
            return 2;
        }
        if freeze_panes.is_some() && input.is_dir() {
            eprintln!("error: --freeze-panes applies to single-file xlsx exports");
            return 2;
        }
        if !row_outlines.is_empty() && target != "xlsx" {
            eprintln!("error: --row-outline needs an xlsx output");
            return 2;
        }
        if !row_outlines.is_empty() && input.is_dir() {
            eprintln!("error: --row-outline applies to single-file xlsx exports");
            return 2;
        }
        if (!col_outlines.is_empty() || show_outline) && target != "xlsx" {
            eprintln!("error: --col-outline/--show-outline need an xlsx output");
            return 2;
        }
        if (!col_outlines.is_empty() || show_outline) && input.is_dir() {
            eprintln!("error: --col-outline/--show-outline apply to single-file xlsx exports");
            return 2;
        }
        if !sheet_states.is_empty() && target != "xlsx" {
            eprintln!("error: --set-sheet-visibility needs an xlsx output");
            return 2;
        }
        if !sheet_states.is_empty() && input.is_dir() {
            eprintln!("error: --set-sheet-visibility applies to single-file xlsx exports");
            return 2;
        }
        if rewrite_comment_author.is_some() && target != "xlsx" {
            eprintln!("error: --set-comment-author needs an xlsx output");
            return 2;
        }
        if rewrite_comment_author.is_some() && input.is_dir() {
            eprintln!("error: --set-comment-author applies to single-file xlsx exports");
            return 2;
        }
        if clear_comments && target != "xlsx" {
            eprintln!("error: --clear-comments needs an xlsx output");
            return 2;
        }
        if clear_comments && input.is_dir() {
            eprintln!("error: --clear-comments applies to single-file xlsx exports");
            return 2;
        }
        if clear_hyperlinks && target != "xlsx" {
            eprintln!("error: --clear-hyperlinks needs an xlsx output");
            return 2;
        }
        if clear_hyperlinks && input.is_dir() {
            eprintln!("error: --clear-hyperlinks applies to single-file xlsx exports");
            return 2;
        }
        if clear_outlines && target != "xlsx" {
            eprintln!("error: --clear-outlines needs an xlsx output");
            return 2;
        }
        if clear_outlines && input.is_dir() {
            eprintln!("error: --clear-outlines applies to single-file xlsx exports");
            return 2;
        }
        if clear_all_conditional_formats && target != "xlsx" {
            eprintln!("error: --clear-all-conditional-formats needs an xlsx output");
            return 2;
        }
        if clear_all_conditional_formats && input.is_dir() {
            eprintln!("error: --clear-all-conditional-formats applies to single-file xlsx exports");
            return 2;
        }
        if clear_data_validations && target != "xlsx" {
            eprintln!("error: --clear-data-validations needs an xlsx output");
            return 2;
        }
        if clear_data_validations && input.is_dir() {
            eprintln!("error: --clear-data-validations applies to single-file xlsx exports");
            return 2;
        }
        if list_pivot_caches && target != "xlsx" {
            eprintln!("error: --list-pivot-caches needs an xlsx output");
            return 2;
        }
        if list_pivot_caches && input.is_dir() {
            eprintln!("error: --list-pivot-caches applies to single-file xlsx exports");
            return 2;
        }
        if list_page_breaks_json && target != "xlsx" {
            eprintln!("error: --list-page-breaks-json needs an xlsx output");
            return 2;
        }
        if list_page_breaks_json && input.is_dir() {
            eprintln!("error: --list-page-breaks-json applies to single-file xlsx exports");
            return 2;
        }
        if list_page_breaks && target != "xlsx" {
            eprintln!("error: --list-page-breaks needs an xlsx output");
            return 2;
        }
        if list_page_breaks && input.is_dir() {
            eprintln!("error: --list-page-breaks applies to single-file xlsx exports");
            return 2;
        }
        if !remove_pivots.is_empty() && target != "xlsx" {
            eprintln!("error: --remove-pivot needs an xlsx output");
            return 2;
        }
        if !remove_pivots.is_empty() && input.is_dir() {
            eprintln!("error: --remove-pivot applies to single-file xlsx exports");
            return 2;
        }
        if !table_stripes.is_empty() && target != "xlsx" {
            eprintln!("error: --table-stripes needs an xlsx output");
            return 2;
        }
        if !table_stripes.is_empty() && input.is_dir() {
            eprintln!("error: --table-stripes applies to single-file xlsx exports");
            return 2;
        }
        if !remove_tables.is_empty() && target != "xlsx" {
            eprintln!("error: --remove-table needs an xlsx output");
            return 2;
        }
        if !remove_tables.is_empty() && input.is_dir() {
            eprintln!("error: --remove-table applies to single-file xlsx exports");
            return 2;
        }
        if !table_styles.is_empty() && target != "xlsx" {
            eprintln!("error: --table-style needs an xlsx output");
            return 2;
        }
        if !table_styles.is_empty() && input.is_dir() {
            eprintln!("error: --table-style applies to single-file xlsx exports");
            return 2;
        }
        if list_sheet_visibility && target != "xlsx" {
            eprintln!("error: --list-sheet-visibility needs an xlsx output");
            return 2;
        }
        if list_sheet_visibility && input.is_dir() {
            eprintln!("error: --list-sheet-visibility applies to single-file xlsx exports");
            return 2;
        }
        if show_core_props && target != "xlsx" {
            eprintln!("error: --show-core-props needs an xlsx output");
            return 2;
        }
        if show_core_props && input.is_dir() {
            eprintln!("error: --show-core-props applies to single-file xlsx exports");
            return 2;
        }
        if show_print_layout && target != "xlsx" {
            eprintln!("error: --show-print-layout needs an xlsx output");
            return 2;
        }
        if show_print_layout && input.is_dir() {
            eprintln!("error: --show-print-layout applies to single-file xlsx exports");
            return 2;
        }
        if list_merges && target != "xlsx" {
            eprintln!("error: --list-merges needs an xlsx output");
            return 2;
        }
        if list_merges && input.is_dir() {
            eprintln!("error: --list-merges applies to single-file xlsx exports");
            return 2;
        }
        if !remove_conditional_rules.is_empty() && target != "xlsx" {
            eprintln!("error: --remove-conditional-rule needs an xlsx output");
            return 2;
        }
        if clear_conditional_range.is_some() && target != "xlsx" {
            eprintln!("error: --clear-conditional-formats needs an xlsx output");
            return 2;
        }
        if clear_conditional_range.is_some() && input.is_dir() {
            eprintln!("error: --clear-conditional-formats applies to single-file xlsx exports");
            return 2;
        }
        if list_pivots && target != "xlsx" {
            eprintln!("error: --list-pivots needs an xlsx output");
            return 2;
        }
        if list_pivots && input.is_dir() {
            eprintln!("error: --list-pivots applies to single-file xlsx exports");
            return 2;
        }
        if list_charts && target != "xlsx" {
            eprintln!("error: --list-charts needs an xlsx output");
            return 2;
        }
        if list_charts && input.is_dir() {
            eprintln!("error: --list-charts applies to single-file xlsx exports");
            return 2;
        }
        if list_images && target != "xlsx" {
            eprintln!("error: --list-images needs an xlsx output");
            return 2;
        }
        if list_images && input.is_dir() {
            eprintln!("error: --list-images applies to single-file xlsx exports");
            return 2;
        }
        if list_tables_json && target != "xlsx" {
            eprintln!("error: --list-tables-json needs an xlsx output");
            return 2;
        }
        if list_tables_json && input.is_dir() {
            eprintln!("error: --list-tables-json applies to single-file xlsx exports");
            return 2;
        }
        if list_tables && target != "xlsx" {
            eprintln!("error: --list-tables needs an xlsx output");
            return 2;
        }
        if list_tables && input.is_dir() {
            eprintln!("error: --list-tables applies to single-file xlsx exports");
            return 2;
        }
        if list_tab_colors && target != "xlsx" {
            eprintln!("error: --list-tab-colors needs an xlsx output");
            return 2;
        }
        if list_tab_colors && input.is_dir() {
            eprintln!("error: --list-tab-colors applies to single-file xlsx exports");
            return 2;
        }
        if !rename_defined_names.is_empty() && target != "xlsx" {
            eprintln!("error: --rename-defined-name needs an xlsx output");
            return 2;
        }
        if !rename_defined_names.is_empty() && input.is_dir() {
            eprintln!("error: --rename-defined-name applies to single-file xlsx exports");
            return 2;
        }
        if !comment_texts.is_empty() && target != "xlsx" {
            eprintln!("error: --set-comment-text needs an xlsx output");
            return 2;
        }
        if !comment_texts.is_empty() && input.is_dir() {
            eprintln!("error: --set-comment-text applies to single-file xlsx exports");
            return 2;
        }
        if !retarget_links.is_empty() && target != "xlsx" {
            eprintln!("error: --retarget-link needs an xlsx output");
            return 2;
        }
        if !retarget_links.is_empty() && input.is_dir() {
            eprintln!("error: --retarget-link applies to single-file xlsx exports");
            return 2;
        }
        if !add_defined_names.is_empty() && target != "xlsx" {
            eprintln!("error: --add-defined-name needs an xlsx output");
            return 2;
        }
        if !add_defined_names.is_empty() && input.is_dir() {
            eprintln!("error: --add-defined-name applies to single-file xlsx exports");
            return 2;
        }
        if !remove_defined_names.is_empty() && target != "xlsx" {
            eprintln!("error: --remove-defined-name needs an xlsx output");
            return 2;
        }
        if !remove_defined_names.is_empty() && input.is_dir() {
            eprintln!("error: --remove-defined-name applies to single-file xlsx exports");
            return 2;
        }
        if clear_tab_colors && target != "xlsx" {
            eprintln!("error: --clear-tab-colors needs an xlsx output");
            return 2;
        }
        if !remove_tab_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --remove-tab-color needs an xlsx output");
            return 2;
        }
        if !remove_tab_colors.is_empty() && input.is_dir() {
            eprintln!("error: --remove-tab-color applies to single-file xlsx exports");
            return 2;
        }
        if (!set_workbook_protection.is_empty() || workbook_password_hash.is_some())
            && target != "xlsx"
        {
            eprintln!("error: --set-workbook-protection needs an xlsx output");
            return 2;
        }
        if remove_custom_prop.is_some() && target != "xlsx" {
            eprintln!("error: --remove-custom-prop needs an xlsx output");
            return 2;
        }
        if clear_workbook_protection && target != "xlsx" {
            eprintln!("error: --clear-workbook-protection needs an xlsx output");
            return 2;
        }
        if clear_protection_password && target != "xlsx" {
            eprintln!("error: --clear-protection-password needs an xlsx output");
            return 2;
        }
        if set_protection_hash.is_some() && target != "xlsx" {
            eprintln!("error: --set-protection-hash needs an xlsx output");
            return 2;
        }
        if !protect_unlock_actions.is_empty() && target != "xlsx" {
            eprintln!("error: --protect-unlock-actions needs an xlsx output");
            return 2;
        }
        if !protect_lock_actions.is_empty() && target != "xlsx" {
            eprintln!("error: --protect-lock-actions needs an xlsx output");
            return 2;
        }
        if clear_page_margins && target != "xlsx" {
            eprintln!("error: --clear-page-margins needs an xlsx output");
            return 2;
        }
        if clear_defined_names && target != "xlsx" {
            eprintln!("error: --clear-defined-names needs an xlsx output");
            return 2;
        }
        if clear_defined_names && input.is_dir() {
            eprintln!("error: --clear-defined-names applies to single-file xlsx exports");
            return 2;
        }
        if list_hyperlinks_json && target != "xlsx" {
            eprintln!("error: --list-hyperlinks-json needs an xlsx output");
            return 2;
        }
        if list_hyperlinks_json && input.is_dir() {
            eprintln!("error: --list-hyperlinks-json applies to single-file xlsx exports");
            return 2;
        }
        if list_hyperlinks && target != "xlsx" {
            eprintln!("error: --list-hyperlinks needs an xlsx output");
            return 2;
        }
        if list_hyperlinks && input.is_dir() {
            eprintln!("error: --list-hyperlinks applies to single-file xlsx exports");
            return 2;
        }
        if list_data_validations_json && target != "xlsx" {
            eprintln!("error: --list-data-validations-json needs an xlsx output");
            return 2;
        }
        if list_data_validations_json && input.is_dir() {
            eprintln!("error: --list-data-validations-json applies to single-file xlsx exports");
            return 2;
        }
        if list_data_validations && target != "xlsx" {
            eprintln!("error: --list-data-validations needs an xlsx output");
            return 2;
        }
        if list_data_validations && input.is_dir() {
            eprintln!("error: --list-data-validations applies to single-file xlsx exports");
            return 2;
        }
        if list_conditional_formats_json && target != "xlsx" {
            eprintln!("error: --list-conditional-formats-json needs an xlsx output");
            return 2;
        }
        if list_conditional_formats_json && input.is_dir() {
            eprintln!("error: --list-conditional-formats-json applies to single-file xlsx exports");
            return 2;
        }
        if list_conditional_formats && target != "xlsx" {
            eprintln!("error: --list-conditional-formats needs an xlsx output");
            return 2;
        }
        if list_conditional_formats && input.is_dir() {
            eprintln!("error: --list-conditional-formats applies to single-file xlsx exports");
            return 2;
        }
        if !show_cell_format.is_empty() && target != "xlsx" {
            eprintln!("error: --show-cell-format needs an xlsx output");
            return 2;
        }
        if !show_cell_format.is_empty() && input.is_dir() {
            eprintln!("error: --show-cell-format applies to single-file xlsx exports");
            return 2;
        }
        if show_freeze.is_some() && target != "xlsx" {
            eprintln!("error: --show-freeze needs an xlsx output");
            return 2;
        }
        if show_sparkline_options && target != "xlsx" {
            eprintln!("error: --show-sparkline-options needs an xlsx output");
            return 2;
        }
        if show_sparkline_options && input.is_dir() {
            eprintln!("error: --show-sparkline-options applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_x_axis.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-x-axis needs an xlsx output");
            return 2;
        }
        if sparkline_x_axis.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-x-axis applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_axis_types.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-axis-types needs an xlsx output");
            return 2;
        }
        if sparkline_axis_types.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-axis-types applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_hidden.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-hidden needs an xlsx output");
            return 2;
        }
        if sparkline_hidden.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-hidden applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_axis_range.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-axis-range needs an xlsx output");
            return 2;
        }
        if sparkline_axis_range.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-axis-range applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_empty_cells.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-empty-cells needs an xlsx output");
            return 2;
        }
        if sparkline_empty_cells.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-empty-cells applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_date_axis.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-date-axis needs an xlsx output");
            return 2;
        }
        if sparkline_date_axis.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-date-axis applies to single-file xlsx exports");
            return 2;
        }
        if !sparkline_highlights.is_empty() && target != "xlsx" {
            eprintln!("error: --sparkline-highlight needs an xlsx output");
            return 2;
        }
        if !sparkline_highlights.is_empty() && input.is_dir() {
            eprintln!("error: --sparkline-highlight applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_width.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-width needs an xlsx output");
            return 2;
        }
        if sparkline_width.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-width applies to single-file xlsx exports");
            return 2;
        }
        if sparkline_markers.is_some() && target != "xlsx" {
            eprintln!("error: --sparkline-markers needs an xlsx output");
            return 2;
        }
        if sparkline_markers.is_some() && input.is_dir() {
            eprintln!("error: --sparkline-markers applies to single-file xlsx exports");
            return 2;
        }
        if list_sparklines_json && target != "xlsx" {
            eprintln!("error: --list-sparklines-json needs an xlsx output");
            return 2;
        }
        if list_sparklines_json && input.is_dir() {
            eprintln!("error: --list-sparklines-json applies to single-file xlsx exports");
            return 2;
        }
        if list_sparklines && target != "xlsx" {
            eprintln!("error: --list-sparklines needs an xlsx output");
            return 2;
        }
        if list_sparklines && input.is_dir() {
            eprintln!("error: --list-sparklines applies to single-file xlsx exports");
            return 2;
        }
        if clear_sparklines && target != "xlsx" {
            eprintln!("error: --clear-sparklines needs an xlsx output");
            return 2;
        }
        if clear_sparklines && input.is_dir() {
            eprintln!("error: --clear-sparklines applies to single-file xlsx exports");
            return 2;
        }
        if !sparkline_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --sparkline-color needs an xlsx output");
            return 2;
        }
        if !sparkline_colors.is_empty() && input.is_dir() {
            eprintln!("error: --sparkline-color applies to single-file xlsx exports");
            return 2;
        }
        if !sparklines.is_empty() && target != "xlsx" {
            eprintln!("error: --sparkline needs an xlsx output");
            return 2;
        }
        if !sparklines.is_empty() && input.is_dir() {
            eprintln!("error: --sparkline applies to single-file xlsx exports");
            return 2;
        }
        if !chart_point_labels.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-point-label needs an xlsx output");
            return 2;
        }
        if !chart_point_labels.is_empty() && input.is_dir() {
            eprintln!("error: --chart-point-label applies to single-file xlsx exports");
            return 2;
        }
        if !chart_label_positions.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-label-pos needs an xlsx output");
            return 2;
        }
        if !chart_label_positions.is_empty() && input.is_dir() {
            eprintln!("error: --chart-label-pos applies to single-file xlsx exports");
            return 2;
        }

        if !chart_inverts.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-invert needs an xlsx output");
            return 2;
        }
        if !chart_inverts.is_empty() && input.is_dir() {
            eprintln!("error: --chart-invert applies to single-file xlsx exports");
            return 2;
        }

        if !check_texts.is_empty() && target != "xlsx" {
            eprintln!("error: --check-text needs an xlsx output");
            return 2;
        }
        if !check_texts.is_empty() && input.is_dir() {
            eprintln!("error: --check-text applies to single-file xlsx exports");
            return 2;
        }

        if !check_aboves.is_empty() && target != "xlsx" {
            eprintln!("error: --check-above needs an xlsx output");
            return 2;
        }
        if !check_aboves.is_empty() && input.is_dir() {
            eprintln!("error: --check-above applies to single-file xlsx exports");
            return 2;
        }

        if !check_duplicates.is_empty() && target != "xlsx" {
            eprintln!("error: --check-duplicate needs an xlsx output");
            return 2;
        }
        if !check_duplicates.is_empty() && input.is_dir() {
            eprintln!("error: --check-duplicate applies to single-file xlsx exports");
            return 2;
        }

        if !chart_trendlines.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-trendline needs an xlsx output");
            return 2;
        }
        if !chart_trendlines.is_empty() && input.is_dir() {
            eprintln!("error: --chart-trendline applies to single-file xlsx exports");
            return 2;
        }

        if !check_tops.is_empty() && target != "xlsx" {
            eprintln!("error: --check-top needs an xlsx output");
            return 2;
        }
        if !check_tops.is_empty() && input.is_dir() {
            eprintln!("error: --check-top applies to single-file xlsx exports");
            return 2;
        }

        if !chart_markers.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-marker needs an xlsx output");
            return 2;
        }
        if !chart_markers.is_empty() && input.is_dir() {
            eprintln!("error: --chart-marker applies to single-file xlsx exports");
            return 2;
        }

        if !check_icons.is_empty() && target != "xlsx" {
            eprintln!("error: --check-icon needs an xlsx output");
            return 2;
        }
        if !check_icons.is_empty() && input.is_dir() {
            eprintln!("error: --check-icon applies to single-file xlsx exports");
            return 2;
        }

        if !chart_line_widths.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-line-width needs an xlsx output");
            return 2;
        }
        if !chart_line_widths.is_empty() && input.is_dir() {
            eprintln!("error: --chart-line-width applies to single-file xlsx exports");
            return 2;
        }

        if !chart_smooths.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-smooth needs an xlsx output");
            return 2;
        }
        if !chart_smooths.is_empty() && input.is_dir() {
            eprintln!("error: --chart-smooth applies to single-file xlsx exports");
            return 2;
        }

        if !chart_bar_directions.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-bar-direction needs an xlsx output");
            return 2;
        }
        if !chart_bar_directions.is_empty() && input.is_dir() {
            eprintln!("error: --chart-bar-direction applies to single-file xlsx exports");
            return 2;
        }

        if !chart_plot_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-plot-color needs an xlsx output");
            return 2;
        }
        if !chart_plot_colors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-plot-color applies to single-file xlsx exports");
            return 2;
        }

        if !chart_gap_widths.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-gap-width needs an xlsx output");
            return 2;
        }
        if !chart_gap_widths.is_empty() && input.is_dir() {
            eprintln!("error: --chart-gap-width applies to single-file xlsx exports");
            return 2;
        }

        if !chart_overlaps.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-overlap needs an xlsx output");
            return 2;
        }
        if !chart_overlaps.is_empty() && input.is_dir() {
            eprintln!("error: --chart-overlap applies to single-file xlsx exports");
            return 2;
        }

        if !chart_axis_visible.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-axis-visible needs an xlsx output");
            return 2;
        }
        if !chart_axis_visible.is_empty() && input.is_dir() {
            eprintln!("error: --chart-axis-visible applies to single-file xlsx exports");
            return 2;
        }

        if !chart_tick_labels.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-tick-labels needs an xlsx output");
            return 2;
        }
        if !chart_tick_labels.is_empty() && input.is_dir() {
            eprintln!("error: --chart-tick-labels applies to single-file xlsx exports");
            return 2;
        }

        if !chart_gridlines.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-gridlines needs an xlsx output");
            return 2;
        }
        if !chart_gridlines.is_empty() && input.is_dir() {
            eprintln!("error: --chart-gridlines applies to single-file xlsx exports");
            return 2;
        }

        if !chart_series_names.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-series-name needs an xlsx output");
            return 2;
        }
        if !chart_series_names.is_empty() && input.is_dir() {
            eprintln!("error: --chart-series-name applies to single-file xlsx exports");
            return 2;
        }

        if !chart_types.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-type needs an xlsx output");
            return 2;
        }
        if !chart_types.is_empty() && input.is_dir() {
            eprintln!("error: --chart-type applies to single-file xlsx exports");
            return 2;
        }

        if !chart_series_colors.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-series-color needs an xlsx output");
            return 2;
        }
        if !chart_series_colors.is_empty() && input.is_dir() {
            eprintln!("error: --chart-series-color applies to single-file xlsx exports");
            return 2;
        }

        if !chart_data_labels.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-data-labels needs an xlsx output");
            return 2;
        }
        if !chart_data_labels.is_empty() && input.is_dir() {
            eprintln!("error: --chart-data-labels applies to single-file xlsx exports");
            return 2;
        }

        if !chart_axis_titles.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-axis-title needs an xlsx output");
            return 2;
        }
        if !chart_axis_titles.is_empty() && input.is_dir() {
            eprintln!("error: --chart-axis-title applies to single-file xlsx exports");
            return 2;
        }

        if !chart_legends.is_empty() && target != "xlsx" {
            eprintln!("error: --chart-legend needs an xlsx output");
            return 2;
        }
        if !chart_legends.is_empty() && input.is_dir() {
            eprintln!("error: --chart-legend applies to single-file xlsx exports");
            return 2;
        }

        if auto_filter.is_some() && target != "xlsx" {
            eprintln!("error: --auto-filter needs an xlsx output");
            return 2;
        }
        if auto_filter.is_some() && input.is_dir() {
            eprintln!("error: --auto-filter applies to single-file xlsx exports");
            return 2;
        }

        if !cell_fonts.is_empty() && target != "xlsx" {
            eprintln!("error: --cell-font needs an xlsx output");
            return 2;
        }
        if !cell_fonts.is_empty() && input.is_dir() {
            eprintln!("error: --cell-font applies to single-file xlsx exports");
            return 2;
        }

        if !number_formats.is_empty() && target != "xlsx" {
            eprintln!("error: --cell-format needs an xlsx output");
            return 2;
        }
        if !number_formats.is_empty() && input.is_dir() {
            eprintln!("error: --cell-format applies to single-file xlsx exports");
            return 2;
        }

        if !insert_rows.is_empty() && target != "xlsx" {
            eprintln!("error: --insert-row needs an xlsx output");
            return 2;
        }
        if !insert_rows.is_empty() && input.is_dir() {
            eprintln!("error: --insert-row applies to single-file xlsx exports");
            return 2;
        }

        if !delete_columns.is_empty() && target != "xlsx" {
            eprintln!("error: --delete-column needs an xlsx output");
            return 2;
        }
        if !delete_columns.is_empty() && input.is_dir() {
            eprintln!("error: --delete-column applies to single-file xlsx exports");
            return 2;
        }

        if !delete_rows.is_empty() && target != "xlsx" {
            eprintln!("error: --delete-rows needs an xlsx output");
            return 2;
        }
        if !delete_rows.is_empty() && input.is_dir() {
            eprintln!("error: --delete-rows applies to single-file xlsx exports");
            return 2;
        }

        if !set_cells.is_empty() && target != "xlsx" {
            eprintln!("error: --set-cell needs an xlsx output");
            return 2;
        }
        if !set_cells.is_empty() && input.is_dir() {
            eprintln!("error: --set-cell applies to single-file xlsx exports");
            return 2;
        }

        if !insert_columns.is_empty() && target != "xlsx" {
            eprintln!("error: --insert-column needs an xlsx output");
            return 2;
        }
        if !insert_columns.is_empty() && input.is_dir() {
            eprintln!("error: --insert-column applies to single-file xlsx exports");
            return 2;
        }

        if !add_sheets.is_empty() && target != "xlsx" {
            eprintln!("error: --add-sheet needs an xlsx output");
            return 2;
        }
        if !add_sheets.is_empty() && input.is_dir() {
            eprintln!("error: --add-sheet applies to single-file xlsx exports");
            return 2;
        }

        if freeze_cols.is_some() && target != "xlsx" {
            eprintln!("error: --freeze-cols needs an xlsx output");
            return 2;
        }
        if freeze_rows.is_some() && target != "xlsx" {
            eprintln!("error: --freeze-rows needs an xlsx output");
            return 2;
        }
        if select_cell.is_some() && target != "xlsx" {
            eprintln!("error: --select-cell needs an xlsx output");
            return 2;
        }
        if !add_col_breaks.is_empty() && target != "xlsx" {
            eprintln!("error: --add-col-break needs an xlsx output");
            return 2;
        }
        if !add_page_breaks.is_empty() && target != "xlsx" {
            eprintln!("error: --add-page-break needs an xlsx output");
            return 2;
        }
        if clear_sheet_format && target != "xlsx" {
            eprintln!("error: --clear-sheet-format needs an xlsx output");
            return 2;
        }
        if default_col_width.is_some() && target != "xlsx" {
            eprintln!("error: --default-col-width needs an xlsx output");
            return 2;
        }
        if !custom_prop_dates.is_empty() && target != "xlsx" {
            eprintln!("error: --custom-prop-date needs an xlsx output");
            return 2;
        }
        if !custom_prop_bools.is_empty() && target != "xlsx" {
            eprintln!("error: --custom-prop-bool needs an xlsx output");
            return 2;
        }
        if !custom_prop_numbers.is_empty() && target != "xlsx" {
            eprintln!("error: --custom-prop-num needs an xlsx output");
            return 2;
        }
        if !custom_props.is_empty() && target != "xlsx" {
            eprintln!("error: --custom-prop needs an xlsx output");
            return 2;
        }
        if !custom_prop_dates.is_empty() && input.is_dir() {
            eprintln!("error: --custom-prop-date applies to single-file xlsx exports");
            return 2;
        }
        if !custom_prop_bools.is_empty() && input.is_dir() {
            eprintln!("error: --custom-prop-bool applies to single-file xlsx exports");
            return 2;
        }
        if !custom_prop_numbers.is_empty() && input.is_dir() {
            eprintln!("error: --custom-prop-num applies to single-file xlsx exports");
            return 2;
        }
        if !custom_props.is_empty() && input.is_dir() {
            eprintln!("error: --custom-prop applies to single-file xlsx exports");
            return 2;
        }

        if !batch_hide_rows.is_empty() && target != "xlsx" {
            eprintln!("error: --hide-rows needs an xlsx output");
            return 2;
        }
        if !batch_hide_rows.is_empty() && input.is_dir() {
            eprintln!("error: --hide-rows applies to single-file xlsx exports");
            return 2;
        }

        if !set_row_heights.is_empty() && target != "xlsx" {
            eprintln!("error: --row-heights needs an xlsx output");
            return 2;
        }
        if !set_row_heights.is_empty() && input.is_dir() {
            eprintln!("error: --row-heights applies to single-file xlsx exports");
            return 2;
        }

        if let Some((_, src)) = replace_image.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --replace-image needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --replace-image applies to single-file xlsx exports");
                return 2;
            }
            if !std::path::Path::new(src).is_file() {
                eprintln!("error: replacement image not found: {src}");
                return 2;
            }
        }

        if let Some((_, text)) = image_alt.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --image-alt needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --image-alt applies to single-file xlsx exports");
                return 2;
            }
            let _ = text;
        }

        if let Some(cell) = top_left.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --top-left needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --top-left applies to single-file xlsx exports");
                return 2;
            }
            let _ = cell;
        }

        if let Some(cell) = clear_formula.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --clear-formula needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --clear-formula applies to single-file xlsx exports");
                return 2;
            }
            let _ = cell;
        }

        if let Some((cell, _)) = set_formula.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --set-formula needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --set-formula applies to single-file xlsx exports");
                return 2;
            }
            let _ = cell;
        }

        if let Some((_, title)) = set_chart_title.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --set-chart-title needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --set-chart-title applies to single-file xlsx exports");
                return 2;
            }
            let _ = title;
        }

        if clear_properties && target != "xlsx" {
            eprintln!("error: --clear-properties needs an xlsx output");
            return 2;
        }
        if clear_properties && input.is_dir() {
            eprintln!("error: --clear-properties applies to single-file xlsx exports");
            return 2;
        }

        if right_to_left && target != "xlsx" {
            eprintln!("error: --right-to-left needs an xlsx output");
            return 2;
        }
        if right_to_left && input.is_dir() {
            eprintln!("error: --right-to-left applies to single-file xlsx exports");
            return 2;
        }

        if !col_breaks.is_empty() && target != "xlsx" {
            eprintln!("error: --col-breaks needs an xlsx output");
            return 2;
        }
        if !col_breaks.is_empty() && input.is_dir() {
            eprintln!("error: --col-breaks applies to single-file xlsx exports");
            return 2;
        }

        if print_titles.is_some() && target != "xlsx" {
            eprintln!("error: --print-titles needs an xlsx output");
            return 2;
        }
        if print_titles.is_some() && input.is_dir() {
            eprintln!("error: --print-titles applies to single-file xlsx exports");
            return 2;
        }

        if !row_breaks.is_empty() && target != "xlsx" {
            eprintln!("error: --row-breaks needs an xlsx output");
            return 2;
        }
        if !row_breaks.is_empty() && input.is_dir() {
            eprintln!("error: --row-breaks applies to single-file xlsx exports");
            return 2;
        }

        let resize_chart_value = if let Some((name, width, height)) = resize_chart.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --resize-chart needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --resize-chart applies to single-file xlsx exports");
                return 2;
            }
            Some((name.clone(), *width, *height))
        } else {
            None
        };

        let resize_image_value = if let Some((name, width, height)) = resize_image.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --resize-image needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --resize-image applies to single-file xlsx exports");
                return 2;
            }
            Some((name.clone(), *width, *height))
        } else {
            None
        };

        let rename_name_value = if let Some((from, to)) = rename_name.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --rename-name needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --rename-name applies to single-file xlsx exports");
                return 2;
            }
            Some((from.clone(), to.clone()))
        } else {
            None
        };

        let remove_name_value = if let Some(name) = remove_name.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --remove-name needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --remove-name applies to single-file xlsx exports");
                return 2;
            }
            Some(name.clone())
        } else {
            None
        };

        let remove_comment_value = if let Some(cell) = remove_comment.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --remove-comment needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --remove-comment applies to single-file xlsx exports");
                return 2;
            }
            Some(cell.clone())
        } else {
            None
        };

        let unprotect_value = if unprotect_sheet {
            if target != "xlsx" {
                eprintln!("error: --unprotect needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --unprotect applies to single-file xlsx exports");
                return 2;
            }
            true
        } else {
            false
        };

        let clear_validation_value = if let Some(range) = clear_validation.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --clear-validation needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --clear-validation applies to single-file xlsx exports");
                return 2;
            }
            Some(range.clone())
        } else {
            None
        };

        let remove_link_value = if let Some(cell) = remove_link.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --remove-link needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --remove-link applies to single-file xlsx exports");
                return 2;
            }
            Some(cell.clone())
        } else {
            None
        };

        let clear_print_area_value = if clear_print_area {
            if target != "xlsx" {
                eprintln!("error: --clear-print-area needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --clear-print-area applies to single-file xlsx exports");
                return 2;
            }
            true
        } else {
            false
        };

        let clear_header_footer_value = if clear_header_footer {
            if target != "xlsx" {
                eprintln!("error: --clear-header-footer needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --clear-header-footer applies to single-file xlsx exports");
                return 2;
            }
            true
        } else {
            false
        };

        if show_gridlines && hide_gridlines {
            eprintln!("error: --show-gridlines cannot be combined with --hide-gridlines");
            return 2;
        }
        if show_gridlines && target != "xlsx" {
            eprintln!("error: --show-gridlines needs an xlsx output");
            return 2;
        }
        let hide_gridlines_value = if hide_gridlines {
            if target != "xlsx" {
                eprintln!("error: --hide-gridlines needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --hide-gridlines applies to single-file xlsx exports");
                return 2;
            }
            true
        } else {
            false
        };

        let zoom_value = if let Some(percent) = zoom {
            if target != "xlsx" {
                eprintln!("error: --zoom needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --zoom applies to single-file xlsx exports");
                return 2;
            }
            Some(percent)
        } else {
            None
        };

        let move_chart_value = if let Some((name, anchor)) = move_chart.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --move-chart needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --move-chart applies to single-file xlsx exports");
                return 2;
            }
            Some((name.clone(), anchor.clone()))
        } else {
            None
        };

        let move_image_value = if let Some((name, anchor)) = move_image.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --move-image needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --move-image applies to single-file xlsx exports");
                return 2;
            }
            Some((name.clone(), anchor.clone()))
        } else {
            None
        };

        let remove_chart_value = if let Some(name) = remove_chart.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --remove-chart needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --remove-chart applies to single-file xlsx exports");
                return 2;
            }
            Some(name.clone())
        } else {
            None
        };

        let remove_image_value = if let Some(name) = remove_image.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --remove-image needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --remove-image applies to single-file xlsx exports");
                return 2;
            }
            Some(name.clone())
        } else {
            None
        };

        let clear_filter_value = if clear_filter {
            if target != "xlsx" {
                eprintln!("error: --clear-filter needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --clear-filter applies to single-file xlsx exports");
                return 2;
            }
            true
        } else {
            false
        };

        let clear_freeze_value = if clear_freeze {
            if target != "xlsx" {
                eprintln!("error: --clear-freeze needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --clear-freeze applies to single-file xlsx exports");
                return 2;
            }
            true
        } else {
            false
        };

        let show_all = if show_all_sheets {
            if target != "xlsx" {
                eprintln!("error: --show-all-sheets needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --show-all-sheets applies to single-file xlsx exports");
                return 2;
            }
            true
        } else {
            false
        };

        let active_value = if let Some(name) = active_sheet.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --active-sheet needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --active-sheet applies to single-file xlsx exports");
                return 2;
            }
            Some(name.clone())
        } else {
            None
        };

        let pivot_value = match (
            pivot_name.as_ref(),
            pivot_range.as_ref(),
            pivot_source.as_ref(),
            pivot_row.as_ref(),
            pivot_data.as_ref(),
        ) {
            (Some(name), Some(range), Some(source), Some(row), Some(data)) => {
                if target != "xlsx" {
                    eprintln!("error: --pivot needs an xlsx output");
                    return 2;
                }
                if input.is_dir() {
                    eprintln!("error: --pivot applies to single-file xlsx exports");
                    return 2;
                }
                Some((
                    name.clone(),
                    range.clone(),
                    source.clone(),
                    row.clone(),
                    data.clone(),
                ))
            }
            (None, None, None, None, None) => None,
            _ => {
                eprintln!(
                    "error: --pivot/--pivot-range/--pivot-source/--pivot-row/--pivot-data must be used together"
                );
                return 2;
            }
        };

        let check_rule_values = if check_rules.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --check-rule needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --check-rule applies to single-file xlsx exports");
                return 2;
            }
            Some(check_rules.clone())
        };
        let clear_checks_value = if clear_checks.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --clear-checks needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --clear-checks applies to single-file xlsx exports");
                return 2;
            }
            Some(clear_checks.clone())
        };

        let delete_value = if let Some(name) = delete_sheet.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --delete-sheet needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --delete-sheet applies to single-file xlsx exports");
                return 2;
            }
            Some(name.clone())
        } else {
            None
        };

        let copy_value = if let Some((source, new)) = copy_sheet.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --copy-sheet needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --copy-sheet applies to single-file xlsx exports");
                return 2;
            }
            Some((source.clone(), new.clone()))
        } else {
            None
        };

        let unmerge_value = if unmerge_ranges.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --unmerge needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --unmerge applies to single-file xlsx exports");
                return 2;
            }
            Some(unmerge_ranges.clone())
        };

        let table_value = match (table_name.as_ref(), table_range.as_ref()) {
            (Some(name), Some(range)) => {
                if target != "xlsx" {
                    eprintln!("error: --table/--table-range need an xlsx output");
                    return 2;
                }
                if input.is_dir() {
                    eprintln!("error: --table applies to single-file xlsx exports");
                    return 2;
                }
                Some((name.clone(), range.clone()))
            }
            (None, None) => None,
            _ => {
                eprintln!("error: --table and --table-range must be used together");
                return 2;
            }
        };

        let image_values = if image_specs.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --image needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --image applies to single-file xlsx exports");
                return 2;
            }
            Some(image_specs.clone())
        };

        let border_values = if border_specs.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --border needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --border applies to single-file xlsx exports");
                return 2;
            }
            Some(border_specs.clone())
        };

        let rename_value = if let Some((old, new)) = rename_sheet.as_ref() {
            if target != "xlsx" {
                eprintln!("error: --rename-sheet needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --rename-sheet applies to single-file xlsx exports");
                return 2;
            }
            Some((old.clone(), new.clone()))
        } else {
            None
        };

        let font_color_values = if font_colors.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: --font-color needs an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: --font-color applies to single-file xlsx exports");
                return 2;
            }
            let mut merged: std::collections::BTreeMap<String, String> =
                std::collections::BTreeMap::new();
            for (cell, rgb) in &font_colors {
                merged.insert(cell.clone(), rgb.clone());
            }
            Some(merged.into_iter().collect::<Vec<_>>())
        };

        let align_value = if align_specs.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: alignment flags need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: alignment flags apply to single-file xlsx exports");
                return 2;
            }
            let mut merged: std::collections::BTreeMap<String, csvx_core::xlsx::CellAlignmentSpec> =
                std::collections::BTreeMap::new();
            for spec in &align_specs {
                let entry = merged
                    .entry(spec.cell.clone())
                    .or_insert_with(|| spec.clone());
                if spec.horizontal.is_some() {
                    entry.horizontal = spec.horizontal.clone();
                }
                if spec.vertical.is_some() {
                    entry.vertical = spec.vertical.clone();
                }
                entry.wrap |= spec.wrap;
            }
            Some(merged.into_values().collect::<Vec<_>>())
        };

        let cell_styles_value = if style_specs.is_empty() {
            None
        } else {
            if target != "xlsx" {
                eprintln!("error: style flags need an xlsx output");
                return 2;
            }
            if input.is_dir() {
                eprintln!("error: style flags apply to single-file xlsx exports");
                return 2;
            }
            let mut merged: std::collections::BTreeMap<String, csvx_core::xlsx::CellStyleSpec> =
                std::collections::BTreeMap::new();
            for spec in &style_specs {
                let entry = merged
                    .entry(spec.cell.clone())
                    .or_insert_with(|| spec.clone());
                if spec.font.is_some() {
                    entry.font = spec.font.clone();
                }
                entry.bold |= spec.bold;
                entry.italic |= spec.italic;
                if spec.fill.is_some() {
                    entry.fill = spec.fill.clone();
                }
                entry.border |= spec.border;
            }
            Some(merged.into_values().collect::<Vec<_>>())
        };

        // Workbook protection rides the export stream: the writer emits the tag
        // while building workbook.xml, so no second zip pass rewrites the file.
        let workbook_protection =
            if set_workbook_protection.is_empty() && workbook_password_hash.is_none() {
                None
            } else {
                match csvx_core::xlsx::WorkbookProtectionSpec::new(
                    set_workbook_protection.clone(),
                    workbook_password_hash.clone(),
                ) {
                    Ok(spec) => Some(spec),
                    Err(error) => {
                        eprintln!("error: {error}");
                        // Keep the pre-stream exit code for an invalid lock/hash.
                        return 1;
                    }
                }
            };
        let result = if xlsx_options {
            csvx_core::xlsx::csv_to_xlsx_with_all_and_protection(
                &input,
                &out,
                delimiter,
                &tx,
                &rules,
                &column_formats,
                &data_validations,
                &column_widths,
                !no_freeze,
                !no_auto_filter,
                protect_sheet,
                protect_password.as_deref(),
                protect_objects,
                protect_scenarios,
                workbook_protection.as_ref(),
            )
        } else {
            csvx_core::engine::convert_format(&input, &out, &target, delimiter, &tx)
        };
        drop(tx);
        let _ = reporter.join();
        return match result {
            Ok(()) => {
                if let Some(properties) = doc_properties.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_core_properties(&out, properties)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(ranges) = merge_ranges.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_merge_cells(&out, ranges) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(names) = hidden_sheets.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_hide_sheets(&out, names) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(area) = print_area_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_print_area(&out, area) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(setup) = page_setup_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_page_setup(&out, setup) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(margins) = margins_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_page_margins(&out, margins) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(info) = header_footer_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_header_footer(&out, info) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(groups) = outline_groups_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_row_outlines(&out, groups) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((rows, columns)) = hidden_values.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_hidden_lines(&out, rows, columns)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((name, range, source, row, data)) = pivot_value.as_ref() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_add_pivot_table(&out, name, range, source, row, data)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(rules) = check_rule_values.as_ref() {
                    for (range, formula, color) in rules {
                        if let Err(error) = csvx_core::xlsx::xlsx_add_conditional_format(
                            &out, range, formula, color,
                        ) {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                if let Some(ranges) = clear_checks_value.as_ref() {
                    for range in ranges {
                        if let Err(error) =
                            csvx_core::xlsx::xlsx_clear_conditional_formats(&out, range)
                        {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                if let Some((source, new)) = copy_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_copy_sheet(&out, source, new) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(name) = delete_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_delete_sheet(&out, name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_filter_value {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_auto_filter(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_freeze_value {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_freeze_panes(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if show_all {
                    if let Err(error) = csvx_core::xlsx::xlsx_show_all_sheets(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(name) = active_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_active_sheet(&out, name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(ranges) = unmerge_value.as_ref() {
                    for range in ranges {
                        if let Err(error) = csvx_core::xlsx::xlsx_unmerge_cells(&out, range) {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                if let Some((name, range)) = table_value.as_ref() {
                    let columns = match csvx_core::xlsx::xlsx_header_names(&out, None) {
                        Ok(headers) => headers
                            .into_iter()
                            .map(|(_, header)| header)
                            .collect::<Vec<_>>(),
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    };
                    if let Err(error) = csvx_core::xlsx::xlsx_add_table(&out, name, range, &columns)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(specs) = image_values.as_ref() {
                    for (src, anchor) in specs {
                        if let Err(error) = csvx_core::xlsx::xlsx_add_image(
                            &out,
                            std::path::Path::new(src),
                            anchor,
                            120,
                            80,
                        ) {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                if let Some((name, anchor)) = move_image_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_move_image(&out, name, anchor) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(name) = remove_image_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_image(&out, name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(specs) = border_values.as_ref() {
                    for (cell, style, rgb) in specs {
                        if let Err(error) = csvx_core::xlsx::xlsx_set_cell_border(
                            &out,
                            std::slice::from_ref(cell),
                            style,
                            rgb,
                        ) {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                if let Some((old, new)) = rename_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_rename_sheet(&out, old, new) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(pairs) = font_color_values.as_ref() {
                    for (cell, rgb) in pairs {
                        if let Err(error) = csvx_core::xlsx::xlsx_set_font_color(
                            &out,
                            std::slice::from_ref(cell),
                            rgb,
                        ) {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                if let Some(alignments) = align_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_cell_alignment(&out, alignments) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(styles) = cell_styles_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_cell_styles(&out, styles) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(theme) = theme_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_theme(&out, theme) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(spec) = chart_spec.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_add_chart(&out, spec) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_print_area_value {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_print_area(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_header_footer_value {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_header_footer(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if hide_gridlines_value {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sheet_gridlines(&out, false) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if show_gridlines {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sheet_gridlines(&out, true) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(percent) = zoom_value {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sheet_zoom(&out, percent) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((name, anchor)) = move_chart_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_move_chart(&out, name, anchor) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(name) = remove_chart_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_chart(&out, name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(pairs) = link_values.as_ref() {
                    let sheet = match csvx_core::xlsx::xlsx_sheet_names(&out) {
                        Ok(names) => names.into_iter().next().unwrap_or_default(),
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    };
                    let links: Vec<csvx_core::xlsx::CellHyperlink> = pairs
                        .iter()
                        .map(|(cell, target)| csvx_core::xlsx::CellHyperlink {
                            cell: cell.clone(),
                            target: target.clone(),
                            display: None,
                            internal: false,
                        })
                        .collect();
                    let _ = sheet;
                    if let Err(error) = csvx_core::xlsx::xlsx_set_hyperlinks(&out, &links) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if unprotect_value {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sheet_protection(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(range) = clear_validation_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_data_validation(&out, range) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(cell) = remove_link_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_hyperlink(&out, cell) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (cell, target) in retarget_links.clone() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_retarget_hyperlink(&out, &cell, &target)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(pairs) = comment_values.as_ref() {
                    let sheet = match csvx_core::xlsx::xlsx_sheet_names(&out) {
                        Ok(names) => names.into_iter().next().unwrap_or_default(),
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    };
                    let author = comment_author.clone().unwrap_or_else(|| "csvx".to_string());
                    let comments: Vec<csvx_core::xlsx::CellComment> = pairs
                        .iter()
                        .map(|(cell, text)| csvx_core::xlsx::CellComment {
                            sheet: sheet.clone(),
                            cell: cell.clone(),
                            author: Some(author.clone()),
                            text: text.clone(),
                        })
                        .collect();
                    if let Err(error) = csvx_core::xlsx::xlsx_set_comments(&out, &comments) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((cell, formula)) = set_formula.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_cell_formula(&out, cell, formula)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (cell, text) in comment_texts.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_comment_text(&out, &cell, &text) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, position) in chart_label_positions.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_position(
                        &out, name, *series, position,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, invert) in chart_inverts.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_invert_negative(
                        &out, name, *series, *invert,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (sheet, source, target_cell, kind) in sparklines.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_add_sparkline(
                        &out,
                        sheet.as_deref(),
                        source,
                        target_cell,
                        kind,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (sheet, target, rgb) in sparkline_colors.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sparkline_style(
                        &out,
                        Some(sheet.as_str()),
                        target,
                        rgb,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if clear_sparklines {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sparklines(&out, None) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if list_sparklines {
                    match csvx_core::xlsx::xlsx_read_sparklines(&out, None) {
                        Ok(entries) => {
                            for (index, entry) in entries.iter().enumerate() {
                                println!(
                                    "{index}: {} -> {} [{}]",
                                    entry.source, entry.target, entry.kind
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_sparklines_json {
                    match csvx_core::xlsx::xlsx_read_sparklines(&out, None) {
                        Ok(entries) => {
                            let mut parts: Vec<String> = Vec::new();
                            for (index, entry) in entries.iter().enumerate() {
                                parts.push(format!(
                                    "{{\"index\":{index},\"source\":\"{}\",\"target\":\"{}\",\"kind\":\"{}\"}}",
                                    entry.source, entry.target, entry.kind
                                ));
                            }
                            println!("[{}]", parts.join(","));
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if let Some(points) = sparkline_width {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_line_weight(&out, None, points)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some(enabled) = sparkline_markers {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_markers(&out, None, enabled)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (target, enabled) in sparkline_highlights.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_highlight(&out, None, target, *enabled)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some(enabled) = sparkline_date_axis {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_date_axis(&out, None, enabled)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some(mode) = sparkline_empty_cells.as_deref() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_empty_cells(&out, None, mode)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some((low, high)) = sparkline_axis_range {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_axis_range(&out, None, low, high)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some(enabled) = sparkline_hidden {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_display_hidden(&out, None, enabled)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some((min, max)) = sparkline_axis_types.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sparkline_axis_types(
                        &out,
                        None,
                        min.as_deref(),
                        max.as_deref(),
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some(enabled) = sparkline_x_axis {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sparkline_display_x_axis(&out, None, enabled)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if clear_sparkline_colors {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sparkline_colors(&out, None) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some(kind) = sparkline_kind.as_deref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sparkline_type(&out, None, kind) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for index in remove_sparklines.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_sparkline(&out, None, *index) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (index, source, target) in retarget_sparklines.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_retarget_sparkline(&out, None, *index, source, target)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if clear_sparkline_options {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sparkline_options(&out, None) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some((sheet, x, y, cell)) = freeze_panes.clone() {
                    let target_sheet = sheet.as_deref();
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_freeze_panes(&out, target_sheet, x, y, &cell)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for pivot in remove_pivots.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_pivot_table(&out, &pivot) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for table in remove_tables.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_table(&out, &table) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (table, style) in table_styles.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_table_style(&out, &table, &style)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (index, level, hidden) in row_outlines.clone() {
                    let group = csvx_core::xlsx::OutlineGroup {
                        index,
                        level: level as u8,
                        hidden,
                        collapsed: false,
                    };
                    if let Err(error) = csvx_core::xlsx::xlsx_set_row_outlines(&out, &[group]) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (index, level, hidden) in col_outlines.clone() {
                    let group = csvx_core::xlsx::OutlineGroup {
                        index,
                        level: level as u8,
                        hidden,
                        collapsed: false,
                    };
                    if let Err(error) = csvx_core::xlsx::xlsx_set_col_outlines(&out, &[group]) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if clear_outlines {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_outlines(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if show_outline {
                    match csvx_core::xlsx::xlsx_outline(&out, None) {
                        Ok(outline) => {
                            for group in outline.rows {
                                println!("row {} level {}", group.index, group.level);
                            }
                            for group in outline.cols {
                                println!("col {} level {}", group.index, group.level);
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                for (sheet, state) in sheet_states.clone() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sheet_visibility(&out, &sheet, &state)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if list_sheet_visibility {
                    match csvx_core::xlsx::xlsx_sheet_visibility(&out) {
                        Ok(entries) => {
                            for entry in entries {
                                println!("{} {}", entry.name, entry.state);
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if show_core_props {
                    match csvx_core::xlsx::xlsx_core_properties(&out) {
                        Ok(props) => {
                            println!(
                                "title={} creator={} created={} modified={}",
                                props.title.unwrap_or_default(),
                                props.creator.unwrap_or_default(),
                                props.created.unwrap_or_default(),
                                props.modified.unwrap_or_default()
                            );
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if show_print_layout {
                    match csvx_core::xlsx::xlsx_print_layout(&out, None) {
                        Ok(layout) => {
                            let area = layout.print_area.unwrap_or_else(|| "none".to_string());
                            println!("printArea={area}");
                            if let Some(margins) = layout.margins {
                                println!(
                                    "margins l={} r={} t={} b={} h={} f={}",
                                    margins.left,
                                    margins.right,
                                    margins.top,
                                    margins.bottom,
                                    margins.header,
                                    margins.footer
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_merges {
                    match csvx_core::xlsx::xlsx_merged_ranges(&out, None) {
                        Ok(ranges) => {
                            for range in ranges {
                                println!("{range}");
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if let Some(range) = clear_conditional_range.clone() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_clear_conditional_formats(&out, &range)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                for (range, priority) in remove_conditional_rules.clone() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_remove_conditional_rule(&out, &range, priority)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if list_pivots {
                    match csvx_core::xlsx::xlsx_pivot_tables(&out, None) {
                        Ok(pivots) => {
                            for pivot in pivots {
                                println!("{} {} {}", pivot.name, pivot.range, pivot.sheet);
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_charts || list_charts_json {
                    match csvx_core::xlsx::xlsx_charts(&out, None) {
                        Ok(charts) => {
                            if list_charts_json {
                                let names_json = |names: &[String]| {
                                    let mut out = String::from("[");
                                    for (index, name) in names.iter().enumerate() {
                                        if index > 0 {
                                            out.push(',');
                                        }
                                        out.push_str(&json_string(name));
                                    }
                                    out.push(']');
                                    out
                                };
                                print!("[");
                                for (index, chart) in charts.iter().enumerate() {
                                    if index > 0 {
                                        print!(",");
                                    }
                                    print!(
                                        "{{\"sheet\":{},\"kind\":{},\"title\":{},\"series_count\":{},\"series\":{}}}",
                                        json_string(&chart.sheet),
                                        json_string(&chart.kind),
                                        json_optional(&chart.title),
                                        chart.series.len(),
                                        names_json(&chart.series),
                                    );
                                }
                                println!("]");
                            } else {
                                for chart in charts {
                                    println!(
                                        "{} {} {} series={}",
                                        chart.kind,
                                        chart.title.unwrap_or_default(),
                                        chart.sheet,
                                        chart.series.len()
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_images || list_images_json {
                    match csvx_core::xlsx::xlsx_images(&out, None) {
                        Ok(images) => {
                            if list_images_json {
                                print!("[");
                                for (index, image) in images.iter().enumerate() {
                                    if index > 0 {
                                        print!(",");
                                    }
                                    let alt = image.name.as_deref().and_then(|name| {
                                        csvx_core::xlsx::xlsx_image_alt_text(&out, name)
                                            .unwrap_or(None)
                                    });
                                    print!(
                                        "{{\"sheet\":{},\"anchor\":{},\"name\":{},\"media\":{},\"width_emu\":{},\"height_emu\":{},\"anchor_mode\":{},\"alt_text\":{}}}",
                                        json_string(&image.sheet),
                                        json_optional(&image.anchor),
                                        json_optional(&image.name),
                                        json_string(&image.media),
                                        image
                                            .width_emu
                                            .map_or("null".to_string(), |value| value.to_string()),
                                        image
                                            .height_emu
                                            .map_or("null".to_string(), |value| value.to_string()),
                                        json_optional(&image.anchor_mode),
                                        json_optional(&alt),
                                    );
                                }
                                println!("]");
                            } else {
                                for image in images {
                                    println!(
                                        "{} {} {} {}",
                                        image.sheet,
                                        image.anchor.unwrap_or_default(),
                                        image.name.unwrap_or_default(),
                                        image.media
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                for (table, row, col) in table_stripes.clone() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_table_stripes(&out, &table, row, col)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if list_tables_json {
                    match csvx_core::xlsx::xlsx_tables(&out, None) {
                        Ok(tables) => {
                            for table in tables {
                                let mut columns = String::from("[");
                                for (index, column) in table.columns.iter().enumerate() {
                                    if index > 0 {
                                        columns.push(',');
                                    }
                                    columns.push_str(&json_string(column));
                                }
                                columns.push(']');
                                println!(
                                    "{{\"name\":{},\"range\":{},\"sheet\":{},\"style\":{},\"row_stripes\":{},\"col_stripes\":{},\"column_count\":{},\"columns\":{},\"auto_filter\":{},\"totals_row_shown\":{},\"totals_row_count\":{}}}",
                                    json_string(&table.name),
                                    json_string(&table.range),
                                    json_string(&table.sheet),
                                    json_string(table.style.as_deref().unwrap_or("")),
                                    table.row_stripes,
                                    table.col_stripes,
                                    table.columns.len(),
                                    columns,
                                    json_optional(&table.auto_filter),
                                    table.totals_row_shown,
                                    table.totals_row_count
                                        .map(|count| count.to_string())
                                        .unwrap_or_else(|| "null".to_string())
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_tables {
                    match csvx_core::xlsx::xlsx_tables(&out, None) {
                        Ok(tables) => {
                            for table in tables {
                                println!(
                                    "{} {} {} {} {} {}",
                                    table.name,
                                    table.range,
                                    table.sheet,
                                    table.style.unwrap_or_default(),
                                    if table.row_stripes { "rows" } else { "-" },
                                    if table.col_stripes { "cols" } else { "-" }
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_tab_colors {
                    match csvx_core::xlsx::xlsx_sheet_tab_colors(&out) {
                        Ok(colors) => {
                            for color in colors {
                                println!("{} {}", color.sheet, color.color.unwrap_or_default());
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                for (name, value) in add_defined_names.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_defined_name(
                        &out,
                        &name,
                        &value,
                        defined_name_scope.as_deref(),
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                    for (from, to) in rename_defined_names.clone() {
                        if let Err(error) =
                            csvx_core::xlsx::xlsx_rename_defined_name(&out, &from, &to)
                        {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                for name in remove_defined_names.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_defined_name(&out, &name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if clear_defined_names {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_defined_names(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if let Some(author) = rewrite_comment_author.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_comment_author(&out, author) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if clear_comments {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_comments(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_hyperlinks {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_hyperlinks(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if list_hyperlinks_json {
                    match csvx_core::xlsx::xlsx_hyperlinks(&out, None) {
                        Ok(links) => {
                            for link in links {
                                println!(
                                    "{{\"cell\":\"{}\",\"target\":\"{}\",\"display\":\"{}\",\"internal\":{}}}",
                                    link.cell,
                                    link.target,
                                    link.display.unwrap_or_default(),
                                    link.internal
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_hyperlinks {
                    match csvx_core::xlsx::xlsx_hyperlinks(&out, None) {
                        Ok(links) => {
                            for link in links {
                                println!("{} {}", link.cell, link.target);
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if clear_data_validations {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_data_validations(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if list_data_validations_json {
                    match csvx_core::xlsx::xlsx_data_validations(&out, None) {
                        Ok(rules) => {
                            for rule in rules {
                                println!(
                                    "{{\"column\":\"{}\",\"kind\":\"{}\",\"operator\":\"{}\",\"formula1\":\"{}\",\"formula2\":\"{}\"}}",
                                    rule.column,
                                    rule.kind,
                                    rule.operator,
                                    rule.formula1.unwrap_or_default(),
                                    rule.formula2.unwrap_or_default()
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_data_validations {
                    match csvx_core::xlsx::xlsx_data_validations(&out, None) {
                        Ok(rules) => {
                            for rule in rules {
                                println!(
                                    "{} {} {} {}",
                                    rule.column,
                                    rule.kind,
                                    rule.operator,
                                    rule.formula1.unwrap_or_default()
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if clear_all_conditional_formats {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_all_conditional_formats(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if list_conditional_formats_json {
                    match csvx_core::xlsx::xlsx_conditional_formats(&out, None) {
                        Ok(rules) => {
                            for rule in rules {
                                println!(
                                    "{{\"range\":\"{}\",\"rule_type\":\"{}\",\"operator\":\"{}\",\"value\":\"{}\",\"color\":\"{}\"}}",
                                    rule.range,
                                    rule.rule_type,
                                    rule.operator.unwrap_or_default(),
                                    rule.value.unwrap_or_default(),
                                    rule.color.unwrap_or_default()
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_conditional_formats {
                    match csvx_core::xlsx::xlsx_conditional_formats(&out, None) {
                        Ok(rules) => {
                            for rule in rules {
                                println!(
                                    "{} {} {} {}",
                                    rule.range,
                                    rule.rule_type,
                                    rule.operator.unwrap_or_default(),
                                    rule.value.unwrap_or_default()
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if let Some(sheet) = show_freeze.as_ref() {
                    let target_sheet = sheet.as_ref().map(|name| name.as_str());
                    match csvx_core::xlsx::xlsx_freeze_pane_for(&out, target_sheet) {
                        Ok(Some(pane)) => println!(
                            "frozen: x={} y={} cell={}",
                            pane.x_split, pane.y_split, pane.top_left_cell
                        ),
                        Ok(None) => println!("frozen: none"),
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if show_sparkline_options {
                    match csvx_core::xlsx::xlsx_read_sparkline_options(&out, None) {
                        Ok(options) => println!(
                            "kind={} empty={} markers={} high={} low={} first={} last={} negative={} dateAxis={} hidden={} xAxis={} weight={} min={} max={} minType={} maxType={} seriesColor={} negativeColor={} axisColor={}",
                            options.kind,
                            options.empty_cells,
                            u8::from(options.markers),
                            u8::from(options.high),
                            u8::from(options.low),
                            u8::from(options.first),
                            u8::from(options.last),
                            u8::from(options.negative),
                            u8::from(options.date_axis),
                            u8::from(options.display_hidden),
                            u8::from(options.display_x_axis),
                            options
                                .line_weight
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "-".to_string()),
                            options
                                .manual_min
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "-".to_string()),
                            options
                                .manual_max
                                .map(|value| value.to_string())
                                .unwrap_or_else(|| "-".to_string()),
                            options.min_axis_type.as_deref().unwrap_or("-"),
                            options.max_axis_type.as_deref().unwrap_or("-"),
                            options.series_color.as_deref().unwrap_or("-"),
                            options.negative_color.as_deref().unwrap_or("-"),
                            options.axis_color.as_deref().unwrap_or("-"),
                        ),
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                for (range, text, color) in check_texts.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_add_contains_text_rule(&out, range, text, color)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (range, color) in check_aboves.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_add_above_average_rule(&out, range, color)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (range, color) in check_duplicates.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_add_duplicate_rule(&out, range, color)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, kind) in chart_trendlines.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_add_chart_trendline(&out, name, *series, kind)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (range, rank, color) in check_tops.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_add_top10_format(&out, range, *rank, color)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, symbol) in chart_markers.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_marker(&out, name, *series, symbol)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (range, icon) in check_icons.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_add_icon_set(&out, range, icon) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, width) in chart_line_widths.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_line_width(&out, name, *width)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, smooth) in chart_smooths.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_smooth(&out, name, *smooth)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, direction) in chart_bar_directions.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_bar_direction(&out, name, direction)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, rgb) in chart_plot_colors.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_plot_area_color(&out, name, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, width) in chart_gap_widths.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_gap_width(&out, name, *width)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, overlap) in chart_overlaps.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_overlap(&out, name, *overlap)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, visible) in chart_axis_visible.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_axis_visible(&out, name, axis, *visible)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, position) in chart_tick_labels.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_tick_labels(&out, name, axis, position)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, enabled) in chart_gridlines.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_gridlines(&out, name, axis, *enabled)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, text) in chart_series_names.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_series_name(&out, name, *series, text)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, kind) in chart_types.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_type(&out, name, kind) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, rgb) in chart_series_colors.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_series_color(&out, name, *series, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, enabled) in chart_data_labels.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_labels(&out, name, *enabled)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, title) in chart_axis_titles.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_axis_title(&out, name, axis, title)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, position) in chart_legends.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_legend(&out, name, position)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(range) = auto_filter.as_deref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_auto_filter(&out, range) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (cells, name) in cell_fonts.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_cell_font_name(&out, cells, name)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (cells, code) in number_formats.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_cell_number_format(&out, cells, code)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !show_cell_format.is_empty() {
                    match csvx_core::xlsx::xlsx_cell_number_formats_for(
                        &out,
                        show_cell_format_sheet.as_deref(),
                        &show_cell_format,
                    ) {
                        Ok(entries) => {
                            for (cell, code) in entries {
                                println!("{cell}={code}");
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                for row in insert_rows.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_insert_rows(&out, *row) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for column in delete_columns.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_delete_column(&out, *column) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !delete_rows.is_empty() {
                    if let Err(error) = csvx_core::xlsx::xlsx_delete_rows(&out, &delete_rows) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (cell, value) in set_cells.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_cell_value(&out, cell, value) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for column in insert_columns.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_insert_column(&out, *column) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for name in add_sheets.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_add_empty_sheet(&out, name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, value) in custom_props.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_custom_property(&out, name, value)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, number) in custom_prop_numbers.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_custom_property_number(&out, name, *number)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, flag) in custom_prop_bools.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_custom_property_bool(&out, name, *flag)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, stamp) in custom_prop_dates.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_custom_property_date(&out, name, stamp)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(width) = default_col_width {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_default_column_width_for(
                        &out,
                        sheet.as_deref(),
                        width,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(height) = default_row_height {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_default_row_height_for(
                        &out,
                        sheet.as_deref(),
                        height,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_sheet_format {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sheet_format_defaults(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !batch_hide_rows.is_empty() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_hidden_rows(&out, &batch_hide_rows)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !set_row_heights.is_empty() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_row_heights(&out, &set_row_heights)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((name, src)) = replace_image.as_ref() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_replace_image(&out, name, std::path::Path::new(src))
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((name, text)) = image_alt.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_image_alt_text(&out, name, text) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(cell) = top_left.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sheet_top_left_cell(&out, cell) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(cell) = clear_formula.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_cell_formula(&out, cell) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((name, title)) = set_chart_title.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_title(&out, name, title) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_properties {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_core_properties(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if right_to_left {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sheet_right_to_left(&out, true) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !col_breaks.is_empty() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_col_breaks(&out, &col_breaks) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(spec) = print_titles.as_ref() {
                    let sheet = match csvx_core::xlsx::xlsx_sheet_names(&out) {
                        Ok(names) => names.into_iter().next().unwrap_or_default(),
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    };
                    let value = if spec.contains('!') {
                        spec.clone()
                    } else {
                        format!("{sheet}!${spec}")
                    };
                    if let Err(error) = csvx_core::xlsx::xlsx_set_print_titles(&out, &value) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !row_breaks.is_empty() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_row_breaks(&out, &row_breaks) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for row in &add_page_breaks {
                    if let Err(error) = csvx_core::xlsx::xlsx_add_row_break(&out, *row) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for col in &add_col_breaks {
                    if let Err(error) = csvx_core::xlsx::xlsx_add_col_break(&out, *col) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if auto_width {
                    if let Err(error) = csvx_core::xlsx::xlsx_autofit_column_widths(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if auto_row_height {
                    if let Err(error) = csvx_core::xlsx::xlsx_autofit_row_heights(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(cell) = select_cell.as_deref() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sheet_selection_for(&out, sheet.as_deref(), cell)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(rows) = freeze_rows {
                    let cell = format!("A{}", rows + 1);
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_freeze_panes(&out, None, 0, rows, &cell)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(cols) = freeze_cols {
                    let cell = format_cell_ref(cols + 1, 1);
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_freeze_panes(&out, None, cols, 0, &cell)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if list_pivot_caches {
                    match csvx_core::xlsx::xlsx_pivot_caches(&out) {
                        Ok(caches) => {
                            for cache in caches {
                                println!(
                                    "{} {} {}",
                                    cache.cache_id,
                                    cache.source_range,
                                    cache.fields.len()
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_page_breaks_json {
                    match (
                        csvx_core::xlsx::xlsx_row_breaks_for(&out, sheet.as_deref()),
                        csvx_core::xlsx::xlsx_col_breaks_for(&out, sheet.as_deref()),
                    ) {
                        (Ok(rows), Ok(cols)) => {
                            let rows_text = rows
                                .iter()
                                .map(|row| row.to_string())
                                .collect::<Vec<_>>()
                                .join(",");
                            let cols_text = cols
                                .iter()
                                .map(|col| col.to_string())
                                .collect::<Vec<_>>()
                                .join(",");
                            println!("{{\"rows\":[{rows_text}],\"cols\":[{cols_text}]}}");
                        }
                        (Err(error), _) | (_, Err(error)) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }

                if list_page_breaks {
                    match (
                        csvx_core::xlsx::xlsx_row_breaks_for(&out, sheet.as_deref()),
                        csvx_core::xlsx::xlsx_col_breaks_for(&out, sheet.as_deref()),
                    ) {
                        (Ok(rows), Ok(cols)) => {
                            let rows_text = rows
                                .iter()
                                .map(|row| row.to_string())
                                .collect::<Vec<_>>()
                                .join(",");
                            let cols_text = cols
                                .iter()
                                .map(|col| col.to_string())
                                .collect::<Vec<_>>()
                                .join(",");
                            println!("rows={rows_text} cols={cols_text}");
                        }
                        (Err(error), _) | (_, Err(error)) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                for (name, series, rgb) in chart_label_fills.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_fill(&out, name, *series, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, rgb) in chart_label_borders.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_border(&out, name, *series, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, width) in chart_label_widths.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_border_width(
                        &out, name, *series, *width,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, dash) in chart_label_dashes.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_border_dash(
                        &out, name, *series, dash,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, percent) in chart_label_alphas.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_border_alpha(
                        &out, name, *series, *percent,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, degrees) in chart_label_rotations.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_rotation(
                        &out, name, *series, *degrees,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, wrap) in chart_label_wraps.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_wrap(&out, name, *series, *wrap)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, anchor) in chart_label_anchors.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_anchor(
                        &out, name, *series, anchor,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, align) in chart_label_aligns.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_alignment(
                        &out, name, *series, align,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, percent) in chart_label_spacings.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_line_spacing(
                        &out, name, *series, *percent,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, points) in chart_label_char_spacings.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_char_spacing(
                        &out, name, *series, *points,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, underline) in chart_label_underlines.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_underline(
                        &out, name, *series, *underline,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, strike) in chart_label_strikes.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_strike(
                        &out, name, *series, *strike,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, percent) in chart_label_baselines.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_baseline(
                        &out, name, *series, *percent,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, bold) in chart_label_bolds.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_bold(&out, name, *series, *bold)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, italic) in chart_label_italics.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_italic(
                        &out, name, *series, *italic,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, size) in chart_label_sizes.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_size(&out, name, *series, *size)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, font) in chart_label_fonts.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_font(&out, name, *series, font)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, enabled) in chart_label_values.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_value(
                        &out, name, *series, *enabled,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, point, visible) in chart_point_labels.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_point_label(
                        &out, name, *series, *point, *visible,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, enabled) in chart_label_bubbles.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_bubble_size(
                        &out, name, *series, *enabled,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, enabled) in chart_label_percents.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_percent(
                        &out, name, *series, *enabled,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, enabled) in chart_label_category_names.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_category_name(
                        &out, name, *series, *enabled,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, enabled) in chart_label_series_names.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_series_name(
                        &out, name, *series, *enabled,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, enabled) in chart_label_legend_keys.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_legend_key(
                        &out, name, *series, *enabled,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, enabled) in chart_label_leaders.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_leader_lines(
                        &out, name, *series, *enabled,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, rgb) in chart_title_borders.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_title_border(&out, name, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, separator) in chart_label_separators.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_separator(
                        &out, name, *series, separator,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, font) in chart_title_fonts.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_title_font(&out, name, font)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, points) in chart_title_sizes.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_title_size(&out, name, *points)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, font) in chart_legend_fonts.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_legend_font(&out, name, font)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, points) in chart_legend_sizes.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_legend_size(&out, name, *points)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, code) in chart_label_formats.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_format(&out, name, *series, code)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, rgb) in chart_axis_colors.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_axis_color(&out, name, axis, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, rgb) in chart_title_colors.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_title_color(&out, name, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, rgb) in chart_legend_colors.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_legend_color(&out, name, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (range, mode, text, color) in check_text_edges.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_add_text_edge_rule(&out, range, mode, text, color)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, rgb) in chart_area_borders.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_area_border(&out, name, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, amount) in chart_error_bars.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_error_bars(&out, name, *series, *amount)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, rgb) in chart_plot_borders.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_plot_border(&out, name, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, rgb) in chart_label_colors.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_data_label_color(&out, name, *series, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, series, percent) in chart_label_text_alphas.iter() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_chart_data_label_text_alpha(
                        &out, name, *series, *percent,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, dash) in chart_grid_dashes.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_gridline_dash(&out, name, axis, dash)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, rgb) in chart_grid_colors.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_gridline_color(&out, name, axis, rgb)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for (name, axis, value) in chart_crosses.iter() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_chart_axis_crosses(&out, name, axis, value)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_breaks && csvx_core::xlsx::xlsx_clear_page_breaks(&out).is_err() {
                    eprintln!("error: failed to clear page breaks");
                    return 1;
                }
                if let Some((name, width, height)) = resize_chart_value.as_ref() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_resize_chart(&out, name, *width, *height)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((name, width, height)) = resize_image_value.as_ref() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_resize_image(&out, name, *width, *height)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some((from, to)) = rename_name_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_rename_defined_name(&out, from, to) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(name) = remove_name_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_defined_name(&out, name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(cell) = remove_comment_value.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_comment(&out, cell) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(color) = tab_color_value.as_ref() {
                    let sheet = match csvx_core::xlsx::xlsx_sheet_names(&out) {
                        Ok(names) => names.into_iter().next().unwrap_or_default(),
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    };
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sheet_tab_colors(
                        &out,
                        &[csvx_core::xlsx::SheetTabColor {
                            sheet,
                            color: Some(color.clone()),
                        }],
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                for sheet in remove_tab_colors.clone() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_sheet_tab_color(&out, &sheet) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }

                if clear_tab_colors {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sheet_tab_colors(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_page_margins {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_page_margins(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !protect_lock_actions.is_empty() {
                    if let Err(error) = csvx_core::xlsx::xlsx_set_sheet_protection_actions(
                        &out,
                        &protect_lock_actions,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !protect_unlock_actions.is_empty() {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sheet_protection_actions(
                        &out,
                        &protect_unlock_actions,
                    ) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(hash) = set_protection_hash.as_ref() {
                    if let Err(error) =
                        csvx_core::xlsx::xlsx_set_sheet_protection_password_hash(&out, hash)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_protection_password {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_sheet_protection_password(&out)
                    {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if clear_workbook_protection {
                    if let Err(error) = csvx_core::xlsx::xlsx_clear_workbook_protection(&out) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if let Some(name) = remove_custom_prop.as_ref() {
                    if let Err(error) = csvx_core::xlsx::xlsx_remove_custom_property(&out, name) {
                        eprintln!("error: {error}");
                        return 1;
                    }
                }
                if !quiet {
                    println!(
                        "✓ converted {} → {} ({target})",
                        input.display(),
                        out.display()
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("error: {e}");
                1
            }
        };
    }

    let from_enc = match from.as_str() {
        "auto" | "" => None,
        other => match parse_name(other) {
            Some(e) => Some(e),
            None => {
                eprintln!("error: unknown encoding: {other}");
                return 2;
            }
        },
    };
    let to_enc: TextEncoding = match to.to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" => TextEncoding::Utf8 { bom: false },
        "utf-8-bom" | "utf8-bom" | "bom" => TextEncoding::Utf8 { bom: true },
        other => {
            eprintln!("error: --to only supports utf-8 or utf-8-bom (got {other})");
            return 2;
        }
    };

    let output = out.unwrap_or_else(|| {
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "output".to_string());
        input.with_file_name(format!("{stem}.utf8.csv"))
    });

    if let Err(code) = check_output(Some(&input), &output) {
        return code;
    }
    let started = Instant::now();
    match encoding::transcode(&input, &output, from_enc, to_enc, 4 * 1024 * 1024) {
        Ok(bytes) => {
            if !quiet {
                println!(
                    "✓ {} bytes → {} ({}) in {:.2}s",
                    bytes,
                    output.display(),
                    if from_enc.is_some() {
                        "forced"
                    } else {
                        "detected"
                    },
                    started.elapsed().as_secs_f64()
                );
            }
            0
        }
        // `transcode` returns the error itself; nothing else printed it.
        Err(e) => report_failure("convert", e),
    }
}
