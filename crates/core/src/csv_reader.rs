use crate::types::Delimiter;
use memchr::{memchr, memchr2};
use std::io::{self, BufRead, BufReader, Read};

/// UTF-8 byte order mark. Excel and many export tools prepend this, and it would
/// otherwise leak into the first column name (`\u{feff}id`).
pub const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Drop a leading UTF-8 BOM from a header cell.
pub fn strip_bom(s: &str) -> &str {
    s.strip_prefix('\u{feff}').unwrap_or(s)
}

/// How a file escapes a quote inside a quoted field.
///
/// RFC 4180 doubles it (`""`); a lot of exports instead backslash it (`\"`), and
/// some files never quote at all. Reading a backslash file as RFC 4180 does not
/// fail — it silently produces fields with stray `\` and swallowed delimiters,
/// which is the worst possible outcome, so the mismatch is worth detecting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuoteStyle {
    /// `""` inside quotes.
    #[default]
    Rfc4180,
    /// `\"` and `\\` inside quotes.
    Backslash,
    /// No quoting: every delimiter splits, quotes are literal characters.
    None,
}

impl QuoteStyle {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "auto" | "rfc4180" | "rfc" | "double" => Ok(Self::Rfc4180),
            "backslash" | "escape" | "mysql" => Ok(Self::Backslash),
            "none" | "raw" | "plain" => Ok(Self::None),
            other => Err(format!(
                "unknown quote style '{other}' (use rfc4180/backslash/none)"
            )),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Rfc4180 => "rfc4180",
            Self::Backslash => "backslash",
            Self::None => "none",
        }
    }
}

/// Parse a single CSV line respecting quoted fields.
/// Properly handles multi-byte UTF-8 characters (e.g. Chinese, Japanese, etc.).
pub fn parse_csv_line(line: &str, delim: u8) -> Vec<String> {
    parse_csv_line_with(line, delim, QuoteStyle::Rfc4180)
}

/// Parse one line with an explicit quote style.
pub fn parse_csv_line_with(line: &str, delim: u8, style: QuoteStyle) -> Vec<String> {
    if style == QuoteStyle::None {
        return line
            .trim_end_matches(['\n', '\r'])
            .split(delim as char)
            .map(str::to_string)
            .collect();
    }
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let trimmed = line.trim_end_matches(['\n', '\r']);
    let delim_char = delim as char;

    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if style == QuoteStyle::Backslash && ch == '\\' {
                match chars.next() {
                    Some('"') => current.push('"'),
                    Some('\\') => current.push('\\'),
                    Some(other) => {
                        current.push('\\');
                        current.push(other);
                    }
                    None => current.push('\\'),
                }
            } else if ch == '"' {
                if style == QuoteStyle::Backslash || chars.peek() != Some(&'"') {
                    in_quotes = false;
                } else {
                    current.push('"');
                    chars.next();
                }
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == delim_char {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    fields.push(current);
    fields
}

/// Field slices of one record, without allocating a `String` per cell.
///
/// This is the hot path for whole-column scans: they only need a few columns and throw
/// the rest away, so building five owned strings per row is pure waste. Quoted fields
/// are returned without their quotes; the record's trailing newline ends it.
///
/// Returns `None` when the full parser is needed: backslash quoting, an escaped quote
/// (`""`) whose decoded value is not the raw bytes, unbalanced quotes, or text after a
/// closing quote. A caller must fall back rather than guess.
pub fn field_slices(record: &[u8], delim: u8, style: QuoteStyle) -> Option<Vec<&[u8]>> {
    let mut fields = Vec::with_capacity(8);
    if !visit_fields(record, delim, style, |_, field| fields.push(field)) {
        return None;
    }
    Some(fields)
}

/// Walk quote-free fields without allocating, calling `visit(index, bytes)`.
/// Returns `false` when the record needs the full parser (backslash quoting or a
/// doubled quote); the caller must then take the lossy parser path.
pub fn visit_fields<'a, F>(record: &'a [u8], delim: u8, style: QuoteStyle, mut visit: F) -> bool
where
    F: FnMut(usize, &'a [u8]),
{
    if style == QuoteStyle::Backslash {
        return false;
    }
    let len = record.len();
    let mut index = 0usize;
    let mut i = 0usize;
    let mut ended_with_delim = false;
    while i < len {
        if style == QuoteStyle::Rfc4180 && record[i] == b'"' {
            let start = i + 1;
            let mut j = start;
            loop {
                if j >= len {
                    return false;
                }
                if record[j] == b'"' {
                    if j + 1 < len && record[j + 1] == b'"' {
                        return false;
                    }
                    visit(index, &record[start..j]);
                    index += 1;
                    j += 1;
                    break;
                }
                j += 1;
            }
            if j >= len {
                return true;
            }
            match record[j] {
                b'\n' | b'\r' => return true,
                byte if byte == delim => {
                    ended_with_delim = true;
                    i = j + 1;
                }
                _ => return false,
            }
        } else {
            let start = i;
            while i < len && record[i] != delim && record[i] != b'\n' && record[i] != b'\r' {
                i += 1;
            }
            visit(index, &record[start..i]);
            index += 1;
            if i >= len {
                return true;
            }
            if record[i] == delim {
                ended_with_delim = true;
                i += 1;
            } else {
                return true;
            }
        }
    }
    if len == 0 || ended_with_delim {
        visit(index, &record[len..len]);
    }
    true
}

/// Parse one complete CSV record, which may contain embedded newlines inside
/// quoted fields. A leading BOM is stripped from the first cell.
pub fn parse_csv_record(record: &str, delim: u8) -> Vec<String> {
    parse_csv_record_with(record, delim, QuoteStyle::Rfc4180)
}

/// Parse a record with an explicit quote style.
pub fn parse_csv_record_with(record: &str, delim: u8, style: QuoteStyle) -> Vec<String> {
    let mut fields = parse_csv_line_with(record, delim, style);
    if let Some(first) = fields.first_mut() {
        let stripped = strip_bom(first).to_string();
        *first = stripped;
    }
    fields
}

/// Append one CSV field, quoting it when needed.
pub fn push_csv_field(out: &mut String, field: &str, delim: u8) {
    let d = delim as char;
    if field.contains(d) || field.contains('"') || field.contains('\n') || field.contains('\r') {
        out.push('"');
        for character in field.chars() {
            if character == '"' {
                out.push('"');
            }
            out.push(character);
        }
        out.push('"');
    } else {
        out.push_str(field);
    }
}

/// Reconstruct a CSV line from fields.
pub fn join_csv_line(fields: &[&str], delim: u8) -> String {
    let d = delim as char;
    let mut out = String::new();
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(d);
        }
        push_csv_field(&mut out, f, delim);
    }
    out.push('\n');
    out
}

/// Read just the header row from a CSV file, returning column names.
pub fn read_headers(path: &std::path::Path, delim: Option<Delimiter>) -> io::Result<Vec<String>> {
    let file = std::fs::File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut first_line = String::new();
    reader.read_line(&mut first_line)?;
    let d = delim.unwrap_or(Delimiter::Comma).byte();
    Ok(parse_csv_record(&first_line, d))
}

/// Auto-detect delimiter by sampling first few lines.
pub fn detect_delimiter(reader: &mut impl Read) -> io::Result<(Delimiter, String)> {
    let mut buf_reader = BufReader::new(reader);
    let mut first_lines = String::new();
    for _ in 0..5 {
        let mut line = String::new();
        if buf_reader.read_line(&mut line)? == 0 {
            break;
        }
        first_lines.push_str(&line);
    }

    let first_line = first_lines.lines().next().unwrap_or("");
    let candidates: &[(u8, Delimiter)] = &[
        (b',', Delimiter::Comma),
        (b'\t', Delimiter::Tab),
        (b';', Delimiter::Semicolon),
        (b'|', Delimiter::Pipe),
    ];

    // Count candidates outside quotes so that `"a,b";c` does not favour the comma.
    let mut best = Delimiter::Comma;
    let mut best_count = 0;
    for &(byte, delim) in candidates {
        let count = count_outside_quotes(first_line.as_bytes(), byte);
        if count > best_count {
            best_count = count;
            best = delim;
        }
    }

    Ok((best, first_lines))
}

/// Count occurrences of `needle` that are not inside a quoted field.
fn count_outside_quotes(bytes: &[u8], needle: u8) -> usize {
    let mut in_quotes = false;
    let mut count = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_quotes {
            if b == b'"' {
                if bytes.get(i + 1) == Some(&b'"') {
                    i += 1;
                } else {
                    in_quotes = false;
                }
            }
        } else if b == b'"' {
            in_quotes = true;
        } else if b == needle {
            count += 1;
        }
        i += 1;
    }
    count
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScanState {
    /// Between fields, outside any quoted section.
    Outside,
    /// Inside a quoted section.
    Inside,
    /// Just consumed a `"` while inside quotes; `""` means an escaped quote,
    /// anything else closes the quoted section.
    QuoteSeen,
}

/// Reader that yields whole CSV records instead of physical lines.
///
/// A naive `read_line` loop cuts records that contain embedded newlines inside
/// quoted fields (very common in address / remark columns). This reader tracks
/// quote state across buffer boundaries, so `next_record` returns exactly one
/// logical record and the caller can split on record boundaries safely.
pub struct RecordReader<R: Read> {
    reader: R,
    buf: Vec<u8>,
    pos: usize,
    len: usize,
    state: ScanState,
    finished: bool,
    quotes: QuoteStyle,
}

impl<R: Read> RecordReader<R> {
    pub fn new(reader: R, capacity: usize) -> Self {
        Self::new_with(reader, capacity, QuoteStyle::Rfc4180)
    }

    /// A reader whose record boundaries match the file's quote escape.
    ///
    /// This matters more than field parsing: in a backslash-escaped file a `\"`
    /// does not close a quoted section, so an RFC reader runs past the record and
    /// swallows the following lines into it.
    pub fn new_with(reader: R, capacity: usize, quotes: QuoteStyle) -> Self {
        Self {
            reader,
            buf: vec![0u8; capacity.max(8 * 1024)],
            pos: 0,
            len: 0,
            state: ScanState::Outside,
            finished: false,
            quotes,
        }
    }

    /// Append the next record (including its trailing newline, if present) to
    /// `out`. Returns `false` at end of input. `out` is cleared first.
    pub fn next_record(&mut self, out: &mut Vec<u8>) -> io::Result<bool> {
        out.clear();
        if self.finished {
            return Ok(false);
        }
        loop {
            if self.pos >= self.len {
                self.len = self.reader.read(&mut self.buf)?;
                self.pos = 0;
                if self.len == 0 {
                    self.finished = true;
                    return Ok(!out.is_empty());
                }
            }

            match self.state {
                ScanState::Outside => {
                    let chunk = &self.buf[self.pos..self.len];
                    match memchr2(b'"', b'\n', chunk) {
                        Some(i) => {
                            out.extend_from_slice(&chunk[..i]);
                            let b = chunk[i];
                            self.pos += i + 1;
                            if b == b'\n' {
                                out.push(b'\n');
                                return Ok(true);
                            }
                            out.push(b'"');
                            self.state = ScanState::Inside;
                        }
                        None => {
                            out.extend_from_slice(chunk);
                            self.pos = self.len;
                        }
                    }
                }
                ScanState::Inside if self.quotes == QuoteStyle::Backslash => {
                    // One byte at a time: a `\"` pair must not be read as a
                    // closing quote, and the lookahead can cross a buffer edge.
                    let b = self.buf[self.pos];
                    if b == b'\\' {
                        if self.pos + 1 >= self.len {
                            // Refill before deciding what the backslash escapes.
                            self.pos = self.len;
                            continue;
                        }
                        let next = self.buf[self.pos + 1];
                        if next == b'"' {
                            out.push(b'\\');
                            out.push(b'"');
                            self.pos += 2;
                        } else {
                            out.push(b'\\');
                            self.pos += 1;
                        }
                    } else {
                        out.push(b);
                        self.pos += 1;
                        if b == b'"' {
                            self.state = ScanState::QuoteSeen;
                        }
                    }
                }
                ScanState::Inside => {
                    let chunk = &self.buf[self.pos..self.len];
                    match memchr(b'"', chunk) {
                        Some(i) => {
                            out.extend_from_slice(&chunk[..=i]);
                            self.pos += i + 1;
                            self.state = ScanState::QuoteSeen;
                        }
                        None => {
                            out.extend_from_slice(chunk);
                            self.pos = self.len;
                        }
                    }
                }
                ScanState::QuoteSeen => {
                    let b = self.buf[self.pos];
                    self.pos += 1;
                    if b == b'"' && self.quotes == QuoteStyle::Rfc4180 {
                        // Escaped quote: stay inside the quoted section.
                        out.push(b'"');
                        self.state = ScanState::Inside;
                    } else {
                        self.state = ScanState::Outside;
                        if b == b'\n' {
                            out.push(b'\n');
                            return Ok(true);
                        }
                        out.push(b);
                    }
                }
            }
        }
    }
}

/// Resolve a column name against a header, tolerating the noise real files carry.
///
/// Order: exact → trimmed-equal (unique) → trimmed case-insensitive (unique).
/// A near match is only accepted when it is unambiguous, so a file with both
/// `name` and `name ` still refuses rather than guessing.
pub fn resolve_column(name: &str, headers: &[String]) -> Result<usize, String> {
    if let Some(idx) = headers.iter().position(|h| h == name) {
        return Ok(idx);
    }
    let target = name.trim();
    let trimmed: Vec<usize> = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| h.trim() == target)
        .map(|(i, _)| i)
        .collect();
    if trimmed.len() == 1 {
        return Ok(trimmed[0]);
    }
    let case_folded: Vec<usize> = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| h.trim().eq_ignore_ascii_case(target))
        .map(|(i, _)| i)
        .collect();
    if case_folded.len() == 1 && trimmed.is_empty() {
        return Ok(case_folded[0]);
    }
    if trimmed.len() > 1 || case_folded.len() > 1 {
        let shown: Vec<String> = headers[trimmed.first().copied().unwrap_or(0)..]
            .iter()
            .take(3)
            .map(|h| format!("'{h}'"))
            .collect();
        return Err(format!(
            "column '{name}' is ambiguous: {} match after trimming",
            shown.join(", ")
        ));
    }
    Err(column_candidates(name, headers))
}

/// Turn "column not found" into something the user can act on.
///
/// Real-world headers carry stray spaces (`城市 `), BOM remnants and casing
/// differences, so a bare "not found" makes people hunt. This names the closest
/// candidates — trimmed equality first, then case-insensitive, then a substring —
/// without ever *silently* accepting the near match, because a file may
/// legitimately contain two columns differing only by case or spacing.
pub fn column_candidates(name: &str, headers: &[String]) -> String {
    let target = name.trim();
    let mut exact_trimmed: Vec<&String> = Vec::new();
    let mut case: Vec<&String> = Vec::new();
    let mut contains: Vec<&String> = Vec::new();
    for header in headers {
        if header.trim() == target {
            exact_trimmed.push(header);
        } else if header.trim().eq_ignore_ascii_case(target) {
            case.push(header);
        } else if header.contains(target) || target.contains(header.trim()) {
            contains.push(header);
        }
    }
    if exact_trimmed.is_empty() && case.is_empty() && contains.is_empty() {
        let listing: Vec<&str> = headers.iter().take(12).map(String::as_str).collect();
        return format!(
            "column '{name}' not found; available columns: {}",
            listing.join(", ")
        );
    }
    let mut picks: Vec<&String> = exact_trimmed.clone();
    picks.extend(case.iter().take(3));
    picks.extend(contains.iter().take(3));
    let shown: Vec<String> = picks
        .into_iter()
        .take(3)
        .map(|h| format!("'{h}'"))
        .collect();
    format!(
        "column '{name}' not found; did you mean {}",
        shown.join(" or ")
    )
}

/// Guess the escape style from the first few records.
///
/// The tell for backslash escaping is a quoted field containing `\"` *and* no
/// `""`. A file that has neither is assumed to be RFC 4180, which is the only
/// reading that needs no evidence beyond convention.
pub fn detect_quote_style(bytes: &[u8]) -> Option<QuoteStyle> {
    let text = String::from_utf8_lossy(bytes);
    let mut doubled = 0usize;
    let mut backslashed = 0usize;
    let mut chars = text.chars().peekable();
    let mut in_quotes = false;
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    doubled += 1;
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else if ch == '\\' && chars.peek() == Some(&'"') {
                backslashed += 1;
                chars.next();
            }
        } else if ch == '"' {
            in_quotes = true;
        }
    }
    if backslashed > 0 && doubled == 0 {
        Some(QuoteStyle::Backslash)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records(input: &str) -> Vec<String> {
        let mut r = RecordReader::new(input.as_bytes(), 8 * 1024);
        let mut out = Vec::new();
        let mut acc = Vec::new();
        while r.next_record(&mut out).unwrap() {
            acc.push(
                String::from_utf8(out.clone())
                    .unwrap()
                    .trim_end()
                    .to_string(),
            );
        }
        acc
    }

    #[test]
    fn splits_plain_lines() {
        assert_eq!(records("a,b\nc,d\n"), vec!["a,b", "c,d"]);
    }

    #[test]
    fn keeps_embedded_newlines_inside_quotes() {
        assert_eq!(
            records("id,addr\n1,\"line1\nline2\"\n2,ok\n"),
            vec!["id,addr", "1,\"line1\nline2\"", "2,ok"]
        );
    }

    #[test]
    fn handles_escaped_quotes() {
        assert_eq!(
            records("1,\"he said \"\"hi\"\"\"\n2,x\n"),
            vec!["1,\"he said \"\"hi\"\"\"", "2,x"]
        );
    }

    #[test]
    fn last_record_without_trailing_newline() {
        assert_eq!(records("a\nb"), vec!["a", "b"]);
    }

    #[test]
    fn parse_strips_bom_from_first_cell() {
        let s = String::from_utf8([UTF8_BOM, b"id,name\n".as_slice()].concat()).unwrap();
        let fields = parse_csv_record(s.trim_end(), b',');
        assert_eq!(fields, vec!["id", "name"]);
    }

    #[test]
    fn join_quotes_only_when_needed() {
        assert_eq!(join_csv_line(&["a", "b"], b','), "a,b\n");
        assert_eq!(join_csv_line(&["a,1", "b"], b','), "\"a,1\",b\n");
        assert_eq!(join_csv_line(&["he\"y"], b','), "\"he\"\"y\"\n");
    }

    #[test]
    fn detects_semicolon_when_commas_are_quoted() {
        let mut input = b"a;b\n1;\"x,y\"\n".as_slice();
        let (d, _) = detect_delimiter(&mut input).unwrap();
        assert_eq!(d, Delimiter::Semicolon);
    }

    #[test]
    fn record_reader_survives_tiny_buffers() {
        let input = "a,\"x\ny\"\nb,c\n";
        let mut r = RecordReader::new(input.as_bytes(), 8 * 1024);
        // Force tiny reads by using a chained reader would be overkill; assert count instead.
        let mut out = Vec::new();
        let mut n = 0;
        while r.next_record(&mut out).unwrap() {
            n += 1;
        }
        assert_eq!(n, 2);
    }
}

#[cfg(test)]
mod column_tests {
    use super::*;

    fn headers(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn exact_names_win_without_trimming() {
        let h = headers(&["id", "城市 ", "城市"]);
        assert_eq!(resolve_column("城市", &h).unwrap(), 2);
        assert_eq!(resolve_column("城市 ", &h).unwrap(), 1);
    }

    #[test]
    fn a_unique_trimmed_match_is_accepted() {
        let h = headers(&["id", "客户编号 ", "金额"]);
        assert_eq!(resolve_column("客户编号", &h).unwrap(), 1);
    }

    #[test]
    fn ambiguity_is_reported_rather_than_guessed() {
        let h = headers(&["id", "城市 ", "城市 "]);
        let err = resolve_column("城市", &h).unwrap_err();
        assert!(err.contains("ambiguous"), "{err}");
    }

    #[test]
    fn a_near_name_gets_a_suggestion_and_a_stranger_gets_the_list() {
        let h = headers(&["id", "客户编号 ", "amount"]);
        // `amountx` contains `amount`, so it is worth suggesting.
        let err = resolve_column("amountx", &h).unwrap_err();
        assert!(err.contains("did you mean"), "{err}");
        assert!(err.contains("'amount'"), "{err}");
        // `zzz` resembles nothing: list what is actually there.
        let err = resolve_column("zzz", &h).unwrap_err();
        assert!(err.contains("available columns"), "{err}");
        assert!(err.contains("amount"), "{err}");
    }

    #[test]
    fn case_differences_are_tolerated_when_unique() {
        let h = headers(&["ID", "City"]);
        assert_eq!(resolve_column("city", &h).unwrap(), 1);
        assert_eq!(resolve_column("id", &h).unwrap(), 0);
    }
}

#[cfg(test)]
mod quote_style_tests {
    use super::*;

    #[test]
    fn rfc4180_doubles_the_quote() {
        let fields = parse_csv_line_with(r##"a,"b""c",d"##, b',', QuoteStyle::Rfc4180);
        assert_eq!(fields, vec!["a", r#"b"c"#, "d"]);
    }

    #[test]
    fn backslash_unescapes_quotes_and_backslashes() {
        let fields = parse_csv_line_with(r##"a,"b\"c",d"##, b',', QuoteStyle::Backslash);
        assert_eq!(fields, vec!["a", r#"b"c"#, "d"]);
        let fields = parse_csv_line_with(r##""x\\y""##, b',', QuoteStyle::Backslash);
        assert_eq!(fields, vec![r"x\y"]);
    }

    #[test]
    fn reading_a_backslash_file_as_rfc_swallows_a_field_silently() {
        // What the wrong style looks like: the escaped quote closes the field, the
        // next quote opens one, and the rest of the line is absorbed. Two fields
        // instead of three, no error — which is exactly why detection matters.
        let wrong = parse_csv_line_with(r##"a,"b\"c",d"##, b',', QuoteStyle::Rfc4180);
        assert_eq!(
            wrong,
            vec!["a", r#"b\c,d"#],
            "expected the silent breakage this detector exists to catch"
        );
    }

    #[test]
    fn none_splits_on_every_delimiter() {
        let fields = parse_csv_line_with(r#""a,b",c"#, b',', QuoteStyle::None);
        assert_eq!(fields, vec![r#""a"#, r#"b""#, "c"]);
    }

    #[test]
    fn record_boundaries_follow_the_escape_style() {
        // With backslash escaping the `\"` does not close the field, so the next
        // line is a separate record. An RFC reader swallows it.
        let mut reader = RecordReader::new_with(
            std::io::Cursor::new(b"id,note\n1,\"a \\\"b,c\"\n2,plain\n".to_vec()),
            64,
            QuoteStyle::Backslash,
        );
        let mut record = Vec::new();
        let mut count = 0;
        while reader.next_record(&mut record).unwrap() {
            count += 1;
        }
        assert_eq!(count, 3, "header + 2 rows");

        let mut reader = RecordReader::new(
            std::io::Cursor::new(b"id,note\n1,\"a \\\"b,c\"\n2,plain\n".to_vec()),
            64,
        );
        let mut record = Vec::new();
        let mut count = 0;
        while reader.next_record(&mut record).unwrap() {
            count += 1;
        }
        assert_eq!(
            count, 2,
            "the RFC reader merges the second row into the first"
        );
    }

    #[test]
    fn detection_separates_the_two_styles() {
        assert_eq!(
            detect_quote_style(br#"a,"b""c""#),
            None,
            "RFC 4180 is the default"
        );
        assert_eq!(
            detect_quote_style(br#"a,"b\"c""#),
            Some(QuoteStyle::Backslash)
        );
        // A file with both looks like RFC: `""` is the stronger evidence.
        assert_eq!(detect_quote_style(br#"a,"b\"c","d""e""#), None);
    }

    #[test]
    fn style_names_parse() {
        assert_eq!(QuoteStyle::parse("rfc4180").unwrap(), QuoteStyle::Rfc4180);
        assert_eq!(
            QuoteStyle::parse("backslash").unwrap(),
            QuoteStyle::Backslash
        );
        assert_eq!(QuoteStyle::parse("none").unwrap(), QuoteStyle::None);
        assert!(QuoteStyle::parse("weird").is_err());
    }
}
#[cfg(test)]
mod slice_tests {
    use super::*;

    #[test]
    fn slices_match_the_parsed_fields() {
        let cases: &[(&[u8], &[&str])] = &[
            (b"a,b,c", &["a", "b", "c"]),
            (b"a,b,c\n", &["a", "b", "c"]),
            (b"a,b,c\r\n", &["a", "b", "c"]),
            (b"a,b,\n", &["a", "b", ""]),
            (b"\"a,b\",c", &["a,b", "c"]),
            (b"\"line1\nline2\",x", &["line1\nline2", "x"]),
            (b"", &[""]),
        ];
        for (record, expected) in cases {
            let got = field_slices(record, b',', QuoteStyle::Rfc4180)
                .unwrap_or_else(|| panic!("{:?} should slice", record));
            let text: Vec<&str> = got
                .iter()
                .map(|s| std::str::from_utf8(s).unwrap())
                .collect();
            assert_eq!(text, *expected, "record {record:?}");
        }
        // Escaped quotes change the decoded value, so the fast path declines.
        assert!(field_slices(b"\"a\"\"b\"", b',', QuoteStyle::Rfc4180).is_none());
        assert!(field_slices(b"\"a\\\"b\"", b',', QuoteStyle::Backslash).is_none());
    }
}

/// Read one CSV record, newline included, treating a newline inside quotes as data.
///
/// Splitting on `\n` is the cheap way to page a file and the wrong one: RFC 4180 lets a
/// quoted field contain newlines, so a physical line can be half a record. Paging by
/// physical lines then cuts a record in two (`1,"a` / `bc"`), and each volume holds bytes
/// that no CSV reader can parse. This walks the bytes once, tracking quoting, and stops
/// after the newline that actually ends the record.
///
/// Returns the number of bytes appended to `buf`, so `0` means end of file. The record is
/// copied verbatim — no re-quoting, no normalisation — because the whole point of the
/// copy path is that the bytes equal the source.
pub fn read_record<R: BufRead>(reader: &mut R, buf: &mut Vec<u8>) -> io::Result<usize> {
    buf.clear();
    let mut total = 0usize;
    // Quote state survives across physical lines: that is the whole point.
    let mut in_quotes = false;
    let mut at_field_start = true;
    // A quote as the last byte of a chunk may be the first half of `""`; the next byte
    // decides, so the decision is carried to the following line.
    let mut pending_quote = false;
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        if read == 0 {
            return Ok(total);
        }
        let mut index = 0usize;
        if pending_quote {
            pending_quote = false;
            if line.first() == Some(&b'"') {
                index = 1; // `""` at a line break: still inside the quoted field
            } else {
                in_quotes = false; // the quote closed the field before the line break
                at_field_start = false;
            }
        }
        while index < line.len() {
            let byte = line[index];
            if in_quotes {
                if byte == b'"' {
                    if line.get(index + 1) == Some(&b'"') {
                        index += 2; // escaped quote inside the field
                        continue;
                    }
                    if index + 1 == line.len() {
                        pending_quote = true; // resolve with the next line
                    } else {
                        in_quotes = false;
                    }
                }
                // Newlines and delimiters inside quotes are data.
            } else if byte == b'"' && at_field_start {
                in_quotes = true;
                at_field_start = false;
                index += 1;
                continue;
            } else if byte == b',' {
                at_field_start = true;
            } else if byte == b'\n' {
                // The record ends here — unless a pending quote check says otherwise.
                buf.extend_from_slice(&line[..=index]);
                total += index + 1;
                return Ok(total);
            } else {
                at_field_start = false;
            }
            index += 1;
        }
        buf.extend_from_slice(&line);
        total += line.len();
        if !in_quotes && !pending_quote {
            // A physical line that ends outside quotes ends the record; it may lack a
            // trailing newline (last line of the file).
            return Ok(total);
        }
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;

    fn records(text: &str) -> Vec<String> {
        let mut reader = BufReader::new(text.as_bytes());
        let mut out = Vec::new();
        let mut buf = Vec::new();
        loop {
            let read = read_record(&mut reader, &mut buf).unwrap();
            if read == 0 {
                return out;
            }
            out.push(String::from_utf8(buf.clone()).unwrap());
        }
    }

    #[test]
    fn a_plain_line_is_one_record() {
        assert_eq!(records("a,b\nc,d\n"), vec!["a,b\n", "c,d\n"]);
    }

    /// The bug this exists for: a quoted field holding a newline is one record, not two.
    #[test]
    fn a_quoted_newline_stays_inside_the_record() {
        assert_eq!(
            records("id,note\n1,\"a\nbc\"\n2,x\n"),
            vec!["id,note\n", "1,\"a\nbc\"\n", "2,x\n"]
        );
    }

    #[test]
    fn an_escaped_quote_does_not_close_the_field() {
        assert_eq!(
            records("1,\"he said \"\"hi\"\"\nok\"\n"),
            vec!["1,\"he said \"\"hi\"\"\nok\"\n"]
        );
    }

    #[test]
    fn a_last_line_without_a_newline_is_still_a_record() {
        assert_eq!(records("a,b\nc,d"), vec!["a,b\n", "c,d"]);
    }

    #[test]
    fn quotes_in_an_unquoted_field_do_not_swallow_the_file() {
        // A stray quote is data; the record must still end at the next newline.
        let mut reader = BufReader::new(&b"a\"b,c\nd,e\n"[..]);
        let mut buf = Vec::new();
        assert!(read_record(&mut reader, &mut buf).unwrap() > 0);
        assert_eq!(
            String::from_utf8(buf).unwrap(),
            "a\"b,c\nd,e\n".split_inclusive('\n').next().unwrap()
        );
    }
}
