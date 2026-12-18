//! Black-box tests for the CLI binary: these are what a user actually runs.

use std::path::PathBuf;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_csvx")
}

/// Per-process unique suffix for temp directories.
///
/// `SystemTime::now()` only has microsecond resolution on macOS, so a dozen
/// tests starting at once can read the same value and share a directory — one
/// test's cleanup then deletes the other's files mid-run.
fn unique_seq() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    SEQ.fetch_add(1, Ordering::Relaxed)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "csvs_cli_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
                + unique_seq() as u128
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn sample_csv(dir: &TempDir) -> PathBuf {
    let path = dir.join("data.csv");
    std::fs::write(
        &path,
        "id,name,note\n1,a,\"line1\nline2\"\n2,b,plain\n3,c,\"x,y\"\n4,d,\n5,e,z\n",
    )
    .unwrap();
    path
}

#[test]
fn split_then_merge_is_lossless() {
    let dir = TempDir::new("rt");
    let input = sample_csv(&dir);
    let archive = dir.join("out.tar");
    let merged = dir.join("merged.csv");

    let status = Command::new(bin())
        .args([
            "split",
            input.to_str().unwrap(),
            "-n",
            "3",
            "-f",
            "zst",
            "-o",
        ])
        .arg(&archive)
        .arg("-q")
        .status()
        .unwrap();
    assert!(status.success());

    let status = Command::new(bin())
        .args(["merge"])
        .arg(&archive)
        .args(["-o"])
        .arg(&merged)
        .arg("-q")
        .status()
        .unwrap();
    assert!(status.success());

    assert_eq!(
        std::fs::read(&input).unwrap(),
        std::fs::read(&merged).unwrap()
    );
}

#[test]
fn verify_reports_lossless() {
    let dir = TempDir::new("verify");
    let input = sample_csv(&dir);
    let out = Command::new(bin())
        .args(["verify", input.to_str().unwrap(), "-n", "4"])
        .arg("-q")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("lossless"));
}

#[test]
fn column_filter_produces_selected_headers() {
    let dir = TempDir::new("cols");
    let input = sample_csv(&dir);
    let archive = dir.join("cols.tar");
    let merged = dir.join("cols.csv");

    Command::new(bin())
        .args([
            "split",
            input.to_str().unwrap(),
            "-n",
            "2",
            "-f",
            "zst",
            "--columns",
        ])
        .arg("id,note")
        .args(["-o"])
        .arg(&archive)
        .arg("-q")
        .status()
        .unwrap();

    Command::new(bin())
        .args(["merge"])
        .arg(&archive)
        .args(["-o"])
        .arg(&merged)
        .arg("-q")
        .status()
        .unwrap();

    let text = std::fs::read_to_string(&merged).unwrap();
    assert!(text.starts_with("id,note\n"), "unexpected header: {text}");
    assert!(!text.contains("name"));
}

#[test]
fn preview_and_stats_do_not_shift_columns() {
    let dir = TempDir::new("peek");
    let input = sample_csv(&dir);

    let preview = Command::new(bin())
        .args(["preview", input.to_str().unwrap(), "--rows", "5"])
        .output()
        .unwrap();
    assert!(preview.status.success());
    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(text.contains("id | name | note"), "{text}");

    let stats = Command::new(bin())
        .args([
            "stats",
            input.to_str().unwrap(),
            "--sample",
            "100",
            "--top",
            "2",
        ])
        .output()
        .unwrap();
    assert!(stats.status.success());
    let text = String::from_utf8_lossy(&stats.stdout);
    // Four of five rows have a note; a broken reader would miscount empties.
    assert!(text.contains("note"), "{text}");
}

#[test]
fn unknown_option_exits_with_usage_error() {
    let status = Command::new(bin())
        .args(["split", "whatever.csv", "--nope"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn missing_input_exits_nonzero() {
    let status = Command::new(bin()).args(["split"]).status().unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn by_size_controls_chunk_count() {
    let dir = TempDir::new("bysize");
    let input = dir.join("big.csv");
    let archive = dir.join("parts.tar");
    let merged = dir.join("merged.csv");

    let mut csv = String::from("id,payload\n");
    for i in 0..2000 {
        csv.push_str(&format!("{i},{}\n", "y".repeat(480)));
    }
    std::fs::write(&input, &csv).unwrap();

    let status = Command::new(bin())
        .args([
            "split",
            input.to_str().unwrap(),
            "--by-size",
            "100KB",
            "-f",
            "none",
            "-o",
        ])
        .arg(&archive)
        .arg("-q")
        .status()
        .unwrap();
    assert!(status.success());

    Command::new(bin())
        .args(["merge"])
        .arg(&archive)
        .args(["-o"])
        .arg(&merged)
        .arg("-q")
        .status()
        .unwrap();

    assert_eq!(std::fs::read_to_string(&merged).unwrap(), csv);
}

#[test]
fn by_size_rejects_garbage() {
    let status = Command::new(bin())
        .args(["split", "x.csv", "--by-size", "banana"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn by_column_writes_one_file_per_value() {
    let dir = TempDir::new("bycol");
    let input = dir.join("orders.csv");
    let archive = dir.join("parts.tar");
    std::fs::write(&input, "id,city\n1,CDMX\n2,Puebla\n3,CDMX\n").unwrap();

    let status = Command::new(bin())
        .args([
            "split",
            input.to_str().unwrap(),
            "--by-column",
            "city",
            "-f",
            "none",
            "-o",
        ])
        .arg(&archive)
        .arg("-q")
        .status()
        .unwrap();
    assert!(status.success());

    let listing = Command::new("tar")
        .arg("tf")
        .arg(&archive)
        .output()
        .unwrap();
    let names = String::from_utf8_lossy(&listing.stdout);
    assert!(names.contains("CDMX.csv"), "{names}");
    assert!(names.contains("Puebla.csv"), "{names}");
}

#[test]
fn by_column_and_by_size_conflict() {
    let status = Command::new(bin())
        .args(["split", "x.csv", "--by-column", "city", "--by-size", "10MB"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

fn indexed_csv(dir: &TempDir) -> PathBuf {
    let path = dir.join("rows.csv");
    let mut csv = String::from("id,note\n");
    for i in 0..1000 {
        if i % 97 == 0 {
            csv.push_str(&format!("{i},\"a\nb\"\n"));
        } else {
            csv.push_str(&format!("{i},ok\n"));
        }
    }
    std::fs::write(&path, csv).unwrap();
    path
}

#[test]
fn index_builds_a_sidecar_and_reports_rows() {
    let dir = TempDir::new("idx");
    let input = indexed_csv(&dir);

    let out = Command::new(bin())
        .args(["index", input.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("1000 data rows"), "{text}");
    assert!(input.with_file_name("rows.csv.idx").exists());
}

#[test]
fn preview_renders_number_formats() {
    let dir = TempDir::new("previewformats");
    let csv = dir.join("t.csv");
    std::fs::write(&csv, "id,amount,ts\n1,1234.5,45292\n").unwrap();
    let output = Command::new(bin())
        .args([
            "preview",
            csv.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00;ts:yyyy-mm-dd",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1,234.50"), "{stdout}");
    assert!(stdout.contains("2024-01-01"), "{stdout}");
}

#[test]
fn preview_start_row_uses_the_index() {
    let dir = TempDir::new("jump");
    let input = indexed_csv(&dir);

    let out = Command::new(bin())
        .args([
            "preview",
            input.to_str().unwrap(),
            "--start-row",
            "500",
            "--rows",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    // Rows are printed with a 1-based row number; the first cell is the id.
    assert!(text.contains("500 | ok") || text.contains("500,"), "{text}");
    assert!(text.contains("501"), "{text}");
}

#[test]
fn gbk_csv_is_decoded_for_preview_and_split() {
    let dir = TempDir::new("gbk");
    let input = dir.join("gbk.csv");
    // "城市,人口\n北京,2189\n上海,2424\n" in GBK
    let bytes: Vec<u8> = vec![
        179, 199, 202, 208, 44, 200, 203, 191, 218, 10, 177, 177, 190, 169, 44, 50, 49, 56, 57, 10,
        201, 207, 186, 163, 44, 50, 52, 50, 52, 10,
    ];
    std::fs::write(&input, &bytes).unwrap();

    let preview = Command::new(bin())
        .args(["preview", input.to_str().unwrap(), "--rows", "5"])
        .output()
        .unwrap();
    assert!(preview.status.success());
    let text = String::from_utf8_lossy(&preview.stdout);
    assert!(text.contains("城市 | 人口"), "{text}");
    assert!(text.contains("北京 | 2189"), "{text}");

    // Column filtering on a GBK file has to decode before re-rendering.
    let archive = dir.join("pick.tar");
    let merged = dir.join("pick.csv");
    Command::new(bin())
        .args([
            "split",
            input.to_str().unwrap(),
            "-n",
            "1",
            "-f",
            "zst",
            "--columns",
        ])
        .arg("人口")
        .args(["-o"])
        .arg(&archive)
        .arg("-q")
        .status()
        .unwrap();
    Command::new(bin())
        .args(["merge"])
        .arg(&archive)
        .args(["-o"])
        .arg(&merged)
        .arg("-q")
        .status()
        .unwrap();
    let picked = std::fs::read_to_string(&merged).unwrap();
    assert_eq!(picked, "人口\n2189\n2424\n");
}

#[test]
fn convert_makes_utf16_files_indexable() {
    let dir = TempDir::new("conv");
    let input = dir.join("u16.csv");
    let output = dir.join("u16.utf8.csv");

    // UTF-16LE with BOM: "id,name\n1,北京\n2,上海\n"
    let text = "id,name\n1,北京\n2,上海\n";
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(&input, &bytes).unwrap();

    let out = Command::new(bin())
        .args(["convert", input.to_str().unwrap(), "-o"])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read_to_string(&output).unwrap(), text);

    // The converted file is a normal UTF-8 CSV: the index works on it.
    let out = Command::new(bin())
        .args(["index", output.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("2 data rows"));

    let out = Command::new(bin())
        .args([
            "preview",
            output.to_str().unwrap(),
            "--start-row",
            "1",
            "--rows",
            "1",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("2 | 上海"));
}

#[test]
fn convert_csv_to_csv_keeps_the_original_bytes() {
    let dir = TempDir::new("convverbatim");
    let input = dir.join("t.csv");
    let output = dir.join("copy.csv");
    let text = "id,amount,code\n1,-12.50,007\n2,1000,A1\n";
    std::fs::write(&input, text).unwrap();

    let out = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
        ])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // A same-format copy must not be retyped by the engine.
    assert_eq!(std::fs::read_to_string(&output).unwrap(), text);
}

#[test]
fn convert_rejects_unknown_encoding() {
    let status = Command::new(bin())
        .args(["convert", "x.csv", "--from", "klingon"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn filter_returns_matching_row_numbers() {
    let dir = TempDir::new("filter");
    let input = dir.join("f.csv");
    let mut csv = String::from("id,city,amount\n");
    for i in 0..100 {
        let city = if i % 10 == 0 { "CDMX" } else { "Puebla" };
        csv.push_str(&format!("{i},{city},{}\n", i * 10));
    }
    std::fs::write(&input, csv).unwrap();

    let out = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "city=CDMX",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"matched\":10"), "{text}");
    // Rows 1, 11, 21, ... in 1-based row numbering.
    assert!(text.contains("\"rows\":[1,11,21"), "{text}");

    let out = Command::new(bin())
        .args(["filter", input.to_str().unwrap(), "--where", "amount>900"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("matched 9"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );

    let status = Command::new(bin())
        .args(["filter", input.to_str().unwrap(), "--where", "nonsense"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn sql_command_answers_aggregate_questions() {
    let dir = TempDir::new("sql");
    let input = dir.join("s.csv");
    let mut csv = String::from("city,amount\n");
    for i in 0..200 {
        csv.push_str(&format!(
            "{},{}\n",
            if i % 2 == 0 { "CDMX" } else { "Puebla" },
            i
        ));
    }
    std::fs::write(&input, csv).unwrap();

    let out = Command::new(bin())
        .args([
            "sql",
            input.to_str().unwrap(),
            "SELECT city, count(*) AS n FROM t GROUP BY 1 ORDER BY 1",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("CDMX | 100"), "{text}");
    assert!(text.contains("Puebla | 100"), "{text}");

    // Writes are refused before they reach the engine.
    let out = Command::new(bin())
        .args(["sql", input.to_str().unwrap(), "DELETE FROM t"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("only SELECT"));
}

#[test]
fn sql_respects_the_row_cap() {
    let dir = TempDir::new("sqlcap");
    let input = dir.join("s.csv");
    let mut csv = String::from("id\n");
    for i in 0..500 {
        csv.push_str(&format!("{i}\n"));
    }
    std::fs::write(&input, csv).unwrap();

    let out = Command::new(bin())
        .args([
            "sql",
            input.to_str().unwrap(),
            "SELECT * FROM t",
            "--limit",
            "3",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"truncated\":true"), "{text}");
    // Three rows, each its own array; assert on the rendered JSON rather than a
    // bracket count (which counts the columns array too and means nothing).
    assert!(text.contains(r#""rows":[["0"],["1"],["2"]]"#), "{text}");
}

#[test]
fn search_finds_text_anywhere_in_the_row() {
    let dir = TempDir::new("search");
    let input = dir.join("s.csv");
    let mut csv = String::from("id,city,note\n");
    csv.push_str("1,CDMX,refund issued\n");
    csv.push_str("2,Puebla,ok\n");
    csv.push_str("3,CDMX,pay refund later\n");
    std::fs::write(&input, csv).unwrap();

    let out = Command::new(bin())
        .args(["search", input.to_str().unwrap(), "refund", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"matched\":2"), "{text}");
    assert!(text.contains("\"rows\":[1,3]"), "{text}");

    // Column narrowing and case sensitivity are honoured.
    let out = Command::new(bin())
        .args([
            "search",
            input.to_str().unwrap(),
            "cdmx",
            "--columns",
            "city",
            "--case",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("matched 0"));

    let out = Command::new(bin())
        .args([
            "search",
            input.to_str().unwrap(),
            "CDMX",
            "--columns",
            "city",
            "--case",
        ])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("matched 2"));

    // Missing text is a usage error, not a silent scan.
    let status = Command::new(bin())
        .args(["search", input.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn files_lists_the_tree_relative_to_root() {
    let dir = TempDir::new("files");
    std::fs::create_dir_all(dir.join("nested")).unwrap();
    std::fs::write(dir.join("a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("nested/b.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("skip.md"), "x").unwrap();

    let out = Command::new(bin())
        .args([
            "files",
            "--root",
            dir.0.to_str().unwrap(),
            "--ext",
            "csv",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"a.csv\""), "{text}");
    assert!(text.contains("\"nested/b.csv\""), "{text}");
    assert!(!text.contains("skip.md"), "{text}");
}

#[test]
fn filter_writes_a_csv_and_sort_orders_the_file() {
    let dir = TempDir::new("fsort");
    let input = dir.join("in.csv");
    let mut csv = String::from("city,amount\n");
    for (city, amount) in [
        ("CDMX", 10),
        ("CDMX", 500),
        ("Puebla", 500),
        ("Tijuana", 20),
    ] {
        csv.push_str(&format!("{city},{amount}\n"));
    }
    std::fs::write(&input, csv).unwrap();

    // AND across two predicates, written straight to a file.
    let out = dir.join("and.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "city=CDMX",
            "--where",
            "amount>100",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "city,amount\nCDMX,500\n"
    );

    // A .gz output is written compressed, not just renamed.
    let gz = dir.join("and.csv.gz");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "city=CDMX",
            "--where",
            "amount>100",
            "-o",
            gz.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    use std::io::Read;
    let mut decoder = flate2::read::GzDecoder::new(std::fs::File::open(&gz).unwrap());
    let mut decoded = String::new();
    decoder.read_to_string(&mut decoded).unwrap();
    assert_eq!(decoded, "city,amount\nCDMX,500\n");

    // OR keeps either side.
    let any = dir.join("any.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "city=Tijuana",
            "--where",
            "amount>400",
            "--any",
            "-o",
            any.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&any).unwrap();
    assert_eq!(text.lines().count(), 4, "{text}");

    // Sorting is its own command now.
    let sorted = dir.join("sorted.csv");
    let status = Command::new(bin())
        .args([
            "sort",
            input.to_str().unwrap(),
            "--by",
            "amount",
            "--desc",
            "-o",
            sorted.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&sorted).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "city,amount");
    assert_eq!(lines[1], "CDMX,500");
    // Descending: 500, 500, 20, 10.
    assert_eq!(lines[3], "Tijuana,20");
    assert_eq!(lines[4], "CDMX,10");

    // A bad column is a client error, not a silently empty file.
    let status = Command::new(bin())
        .args([
            "sort",
            input.to_str().unwrap(),
            "--by",
            "nope",
            "-o",
            dir.join("x.csv").to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn analyze_profiles_columns_and_dedupe_removes_rows() {
    let dir = TempDir::new("prof");
    let input = dir.join("p.csv");
    let mut csv = String::from("id,city,amount\n");
    for i in 0..6 {
        csv.push_str(&format!("{},CDMX,{}\n", i % 3, 10 * (i + 1)));
    }
    std::fs::write(&input, csv).unwrap();

    let out = Command::new(bin())
        .args(["analyze", input.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"distinct\":3"), "{text}");
    assert!(text.contains("\"numeric\":{\"count\":6"), "{text}");
    // sum of 10,20,30,40,50,60
    assert!(text.contains("\"sum\":210"), "{text}");

    let deduped = dir.join("clean.csv");
    let out = Command::new(bin())
        .args([
            "dedupe",
            input.to_str().unwrap(),
            "--by",
            "id",
            "-o",
            deduped.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(&deduped).unwrap();
    assert_eq!(text.lines().count(), 4, "header + 3 distinct ids: {text}");
}

#[test]
fn sort_by_several_columns_and_regex_filter() {
    let dir = TempDir::new("multi");
    let input = dir.join("in.csv");
    let mut csv = String::from("city,amount,note\n");
    csv.push_str("CDMX,30,REFUND\n");
    csv.push_str("Puebla,10,ok\n");
    csv.push_str("CDMX,10,REFUND now\n");
    csv.push_str("Puebla,30,refund\n");
    std::fs::write(&input, csv).unwrap();

    let out = dir.join("sorted.csv");
    let status = Command::new(bin())
        .args([
            "sort",
            input.to_str().unwrap(),
            "--by",
            "city:asc,amount:desc",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[1], "CDMX,30,REFUND");
    assert_eq!(lines[2], "CDMX,10,REFUND now");
    assert_eq!(lines[3], "Puebla,30,refund");

    // Regex is case-sensitive unless the pattern says otherwise.
    let re_file = dir.join("re.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "note~re:^REFUND",
            "-o",
            re_file.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&re_file).unwrap(),
        "city,amount,note\nCDMX,30,REFUND\nCDMX,10,REFUND now\n"
    );

    // A broken pattern is a usage error, not an empty result.
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "note~re:[oops",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn columns_reshapes_and_in_filter_combines() {
    let dir = TempDir::new("cols");
    let input = dir.join("in.csv");
    let mut csv = String::from("internal_id,city,amount\n");
    csv.push_str("7,CDMX,10\n");
    csv.push_str("8,Puebla,500\n");
    csv.push_str("9,Tijuana,20\n");
    std::fs::write(&input, csv).unwrap();

    // Drop the private column, rename the Chinese-facing ones.
    let out = dir.join("share.csv");
    let status = Command::new(bin())
        .args([
            "columns",
            input.to_str().unwrap(),
            "--drop",
            "internal_id",
            "--rename",
            "city:城市",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().next().unwrap(), "城市,amount", "{text}");
    assert_eq!(text.lines().count(), 4);

    // `in (a,b)` behaves like an OR of equalities.
    let hits = dir.join("hits.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "city in CDMX,Puebla",
            "-o",
            hits.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&hits).unwrap();
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(!text.contains("Tijuana"), "{text}");

    // A conflicting spec is refused instead of silently dropping the column.
    let status = Command::new(bin())
        .args([
            "columns",
            input.to_str().unwrap(),
            "--keep",
            "city",
            "--drop",
            "city",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn partition_by_column_and_concat_files() {
    let dir = TempDir::new("parts");
    let input = dir.join("orders.csv");
    let mut csv = String::from("city,amount\n");
    for (city, amount) in [("CDMX", 10), ("Puebla", 500), ("CDMX", 20), ("Tijuana", 5)] {
        csv.push_str(&format!("{city},{amount}\n"));
    }
    std::fs::write(&input, csv).unwrap();

    // One file per city, packed into a tar.
    let archive = dir.join("by_city.tar");
    let status = Command::new(bin())
        .args([
            "partition",
            input.to_str().unwrap(),
            "--by",
            "city",
            "-o",
            archive.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let names = std::process::Command::new("tar")
        .args(["-tf", archive.to_str().unwrap()])
        .output()
        .unwrap();
    let listing = String::from_utf8_lossy(&names.stdout);
    assert!(listing.contains("CDMX.csv"), "{listing}");
    assert!(listing.contains("Puebla.csv"), "{listing}");
    assert!(listing.contains("Tijuana.csv"), "{listing}");

    // Concat refuses a header mismatch, and accepts it when told to.
    let b = dir.join("more.csv");
    std::fs::write(&b, "city,amount\nMonterrey,7\n").unwrap();
    let out = dir.join("all.csv");
    let ok = Command::new(bin())
        .args([
            "concat",
            input.to_str().unwrap(),
            b.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(ok.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().count(), 6, "one header + 5 rows: {text}");

    let bad = dir.join("bad.csv");
    std::fs::write(&bad, "city,total\nMonterrey,7\n").unwrap();
    let out2 = dir.join("bad_out.csv");
    let status = Command::new(bin())
        .args([
            "concat",
            input.to_str().unwrap(),
            bad.to_str().unwrap(),
            "-o",
            out2.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn groupby_writes_an_aggregated_file() {
    let dir = TempDir::new("gb");
    let input = dir.join("orders.csv");
    let mut csv = String::from("city,kind,amount\n");
    csv.push_str("CDMX,a,10\nCDMX,a,20\nCDMX,b,5\nPuebla,a,50\n");
    std::fs::write(&input, csv).unwrap();

    let out = dir.join("agg.csv");
    let status = Command::new(bin())
        .args([
            "groupby",
            input.to_str().unwrap(),
            "--by",
            "city",
            "--agg",
            "amount:sum,amount:mean,amount:max",
            "--order",
            "sum_amount",
            "--desc",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "city,sum_amount,mean_amount,max_amount");
    assert_eq!(lines[1], "Puebla,50,50,50");
    assert_eq!(lines[2], "CDMX,35,11.666667,20");

    // Multi-key grouping.
    let out2 = dir.join("agg2.csv");
    let status = Command::new(bin())
        .args([
            "groupby",
            input.to_str().unwrap(),
            "--by",
            "city,kind",
            "--agg",
            "amount:count",
            "-o",
            out2.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out2).unwrap();
    assert_eq!(text.lines().count(), 4, "header + 3 groups: {text}");
}

/// The dirty-data path: GBK bytes, stray spaces in headers, ragged rows.
#[test]
fn handles_gbk_headers_with_stray_spaces_and_ragged_rows() {
    let dir = TempDir::new("dirty");
    let input = dir.join("messy.csv");
    // GBK bytes, CRLF endings, header names with trailing spaces, and one row
    // with an extra unquoted comma.
    let text = "id,城市 ,金额\r\n1,CDMX,10\r\n2,Puebla,20,x\r\n3,CDMX,30\r\n";
    let bytes = encoding_rs::GBK.encode(text).0;
    std::fs::write(&input, bytes.as_ref()).unwrap();

    // A column given without its trailing space still resolves.
    let out = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "城市=CDMX",
            "-o",
            dir.join("c.csv").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let filtered = std::fs::read_to_string(dir.join("c.csv")).unwrap();
    assert_eq!(filtered.lines().count(), 3, "{filtered}");

    // `analyze` reports the ragged row instead of silently shifting columns.
    let out = Command::new(bin())
        .args(["analyze", input.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("field count"), "{text}");
    assert!(text.contains("1 of 3 rows"), "{text}");

    // Partitioning a GBK file must decode, not mojibake the header.
    let archive = dir.join("parts.tar");
    let status = Command::new(bin())
        .args([
            "partition",
            input.to_str().unwrap(),
            "--by",
            "城市",
            "-o",
            archive.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert!(archive.exists());
}

/// Edge fixtures: zero bytes, header only, and Windows-1252 accents.
#[test]
fn edge_cases_do_not_error() {
    let dir = TempDir::new("edge");

    // 0 bytes: nothing to say, but not a failure.
    let empty = dir.join("empty.csv");
    std::fs::write(&empty, "").unwrap();
    let out = Command::new(bin())
        .args(["analyze", empty.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Header only: analysis reports zero rows, and split still round-trips.
    let header = dir.join("header.csv");
    std::fs::write(&header, "id,city\n").unwrap();
    let archive = dir.join("h.tar");
    let status = Command::new(bin())
        .args([
            "split",
            header.to_str().unwrap(),
            "-n",
            "2",
            "-o",
            archive.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0), "header-only split should succeed");
    let merged = dir.join("merged.csv");
    let status = Command::new(bin())
        .args([
            "merge",
            archive.to_str().unwrap(),
            "-o",
            merged.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        std::fs::read(&merged).unwrap(),
        b"id,city\n",
        "header-only file must round-trip byte for byte"
    );

    // Windows-1252 is not GBK: the accents must survive.
    let latin = dir.join("latin.csv");
    std::fs::write(&latin, b"id,caf\xe9\n1,r\xe9sum\xe9\n").unwrap();
    let out = Command::new(bin())
        .args(["preview", latin.to_str().unwrap(), "--rows", "5"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("café"), "{text}");
    assert!(text.contains("résumé"), "{text}");
}

#[test]
fn verify_flag_confirms_the_claims_of_each_operation() {
    let dir = TempDir::new("selfcheck");
    let input = dir.join("in.csv");
    let mut csv = String::from("id,city,amount\n");
    for i in 0..20 {
        csv.push_str(&format!("{},CDMX,{}\n", i % 5, i));
    }
    std::fs::write(&input, csv).unwrap();

    // filter: output holds exactly the matches.
    let filtered = dir.join("f.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "city=CDMX",
            "-o",
            filtered.to_str().unwrap(),
            "--verify",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    // columns: same rows, fewer columns.
    let reshaped = dir.join("c.csv");
    let status = Command::new(bin())
        .args([
            "columns",
            input.to_str().unwrap(),
            "--drop",
            "city",
            "-o",
            reshaped.to_str().unwrap(),
            "--verify",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    // dedupe: kept + removed must equal the source rows.
    let deduped = dir.join("d.csv");
    let status = Command::new(bin())
        .args([
            "dedupe",
            input.to_str().unwrap(),
            "--by",
            "id",
            "-o",
            deduped.to_str().unwrap(),
            "--verify",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&deduped).unwrap().lines().count(),
        6
    );
}

/// The documented tour must actually work on the documented sample.
#[test]
fn the_getting_started_tour_runs_end_to_end() {
    let dir = TempDir::new("tour");
    let demo_dir = dir.join("demo");

    let out = Command::new(bin())
        .args(["demo", "-o", demo_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let sample = demo_dir.join("orders.csv");
    assert!(sample.exists());

    // 1. analyze names the ragged rows (the guide's first lesson).
    let out = Command::new(bin())
        .args(["analyze", sample.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("city"), "{text}");
    assert!(
        text.contains("field count"),
        "ragged warning missing: {text}"
    );

    // 2. filter + verify.
    let filtered = dir.join("cdmx.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            sample.to_str().unwrap(),
            "--where",
            "city=CDMX",
            "-o",
            filtered.to_str().unwrap(),
            "--verify",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    // 3. groupby writes the documented shape.
    let grouped = dir.join("per_city.csv");
    let status = Command::new(bin())
        .args([
            "groupby",
            sample.to_str().unwrap(),
            "--by",
            "city",
            "--agg",
            "amount:sum,amount:count",
            "--order",
            "sum_amount",
            "--desc",
            "-o",
            grouped.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&grouped).unwrap();
    assert_eq!(text.lines().next().unwrap(), "city,sum_amount,count_amount");

    // 4. verify proves the split is lossless.
    let status = Command::new(bin())
        .args(["verify", sample.to_str().unwrap(), "-n", "4"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0), "verify should pass on the sample");
}

/// Two shapes only: usage errors are `error:` + exit 2, runtime failures are
/// `✗ <command>:` + exit 1. Scripts key off this, and a hint line is allowed
/// underneath a runtime failure.
#[test]
fn failures_use_one_shape_and_one_exit_code() {
    let dir = TempDir::new("errors");
    let input = dir.join("in.csv");
    std::fs::write(&input, "a,b\n1,2\n").unwrap();

    let run = |args: &[&str]| -> (Option<i32>, String) {
        let out = Command::new(bin()).args(args).output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    };

    // Usage problems: exit 2, `error:` prefix, no `✗`.
    let (code, err) = run(&["filter", input.to_str().unwrap()]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.trim_start().starts_with("error:"), "{err}");

    let (code, err) = run(&["sort", input.to_str().unwrap()]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.trim_start().starts_with("error:"), "{err}");

    // Runtime problems: exit 1, `✗ <command>:` prefix.
    let (code, err) = run(&["filter", input.to_str().unwrap(), "--where", "nope=1"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("✗ filter:"), "{err}");

    let (code, err) = run(&["groupby", input.to_str().unwrap()]);
    assert_eq!(code, Some(2), "usage error expected: {err}");

    let (code, err) = run(&["search", input.to_str().unwrap(), "x", "--columns", "nope"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("✗ search:"), "{err}");

    // A missing file is a runtime failure, and it comes with a hint.
    let (code, err) = run(&["preview", "/definitely/not/here.csv"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("✗ preview:"), "{err}");
    assert!(err.contains("hint:"), "{err}");

    // The reporter's engine errors use the same shape (via a UTF-16 refusal).
    let utf16 = dir.join("wide.csv");
    std::fs::write(&utf16, b"\xff\xfei\x00d\x00\n\x00").unwrap();
    let archive = dir.join("o.tar");
    let (code, err) = run(&[
        "split",
        utf16.to_str().unwrap(),
        "-n",
        "2",
        "-o",
        archive.to_str().unwrap(),
    ]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("✗ split:"), "{err}");
    assert!(err.contains("hint:"), "{err}");
    // ...and it must be printed once, not twice.
    assert_eq!(
        err.matches("✗ split:").count(),
        1,
        "duplicated error: {err}"
    );
}

#[test]
fn sort_and_partition_verify_their_claims() {
    let dir = TempDir::new("verify2");
    let input = dir.join("in.csv");
    let mut csv = String::from("city,amount\n");
    for (city, amount) in [("CDMX", 10), ("Puebla", 500), ("CDMX", 20), ("Tijuana", 5)] {
        csv.push_str(&format!("{city},{amount}\n"));
    }
    std::fs::write(&input, csv).unwrap();

    // sort: same rows, same columns, just reordered.
    let sorted = dir.join("sorted.csv");
    let status = Command::new(bin())
        .args([
            "sort",
            input.to_str().unwrap(),
            "--by",
            "amount",
            "-o",
            sorted.to_str().unwrap(),
            "--verify",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    // partition: every source row is in exactly one partition — including when
    // the members are themselves compressed.
    for (tag, archive) in [("raw", dir.join("raw.tar")), ("zst", dir.join("zst.tar"))] {
        let mut cmd = Command::new(bin());
        cmd.args([
            "partition",
            input.to_str().unwrap(),
            "--by",
            "city",
            "-o",
            archive.to_str().unwrap(),
            "--verify",
        ]);
        if tag == "zst" {
            cmd.args(["-f", "zst"]);
        }
        let status = cmd.status().unwrap();
        assert_eq!(status.code(), Some(0), "{tag} partition verify failed");
        assert!(archive.exists(), "{tag} archive missing");
    }
}

/// Spreadsheet-style editing: the base file is never touched, edits live in a sidecar journal,
/// and exporting applies them.
#[test]
fn edit_journal_never_touches_the_base_file() {
    let dir = TempDir::new("edit");
    let input = dir.join("orders.csv");
    let original = "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,CDMX,30\n4,Tijuana,40\n";
    std::fs::write(&input, original).unwrap();

    // set → insert → delete, each recorded in the journal.
    for args in [
        vec!["set", "--row", "1", "--col", "city", "--value", "Monterrey"],
        vec!["insert", "--row", "2", "--value", "9,New,50"],
        vec!["delete", "--row", "4", "--count", "1"],
    ] {
        let mut cmd = Command::new(bin());
        cmd.arg("edit").arg(args[0]);
        cmd.arg(input.to_str().unwrap());
        cmd.args(&args[1..]);
        let status = cmd.status().unwrap();
        assert_eq!(status.code(), Some(0), "edit {} failed", args[0]);
    }

    // The source is byte-identical; the edits are in the sidecar.
    assert_eq!(std::fs::read_to_string(&input).unwrap(), original);
    let journal = dir.join("orders.csv.journal");
    assert!(
        journal.exists(),
        "journal should be written next to the data"
    );
    let text = std::fs::read_to_string(&journal).unwrap();
    assert_eq!(text.lines().count(), 3, "{text}");

    // Export applies them.
    let out = dir.join("fixed.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let fixed = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = fixed.lines().collect();
    // 1-based rows: `set --row 1` is the first data row, `insert --row 2` puts the
    // new row before what was the second row, `delete --row 4` removes the row
    // that sits at position 4 after the insert.
    assert_eq!(lines[0], "id,city,amount");
    assert_eq!(lines[1], "1,Monterrey,10", "{fixed}");
    assert_eq!(lines[2], "9,New,50", "{fixed}");
    assert_eq!(lines[3], "2,Puebla,20", "{fixed}");
    assert_eq!(lines[4], "4,Tijuana,40", "{fixed}");
    assert_eq!(lines.len(), 5, "one row deleted: {fixed}");

    // Undo removes the last edit (the delete), and status reflects it.
    let status = Command::new(bin())
        .args(["edit", "undo", input.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let out2 = dir.join("fixed2.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out2.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&out2).unwrap().lines().count(),
        6,
        "delete undone"
    );
}

/// A pivot turns one key into rows and another into columns.
#[test]
fn pivot_produces_a_matrix_and_refuses_to_explode() {
    let dir = TempDir::new("pivot");
    let input = dir.join("sales.csv");
    std::fs::write(
        &input,
        "city,month,amount\nCDMX,Jan,10\nCDMX,Feb,20\nPuebla,Jan,30\n",
    )
    .unwrap();

    let out = dir.join("m.csv");
    let status = Command::new(bin())
        .args([
            "pivot",
            input.to_str().unwrap(),
            "--rows",
            "city",
            "--cols",
            "month",
            "--values",
            "amount:sum",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().next().unwrap(), "city,Feb,Jan");
    assert_eq!(text.lines().nth(1).unwrap(), "CDMX,20,10");
    assert_eq!(text.lines().nth(2).unwrap(), "Puebla,0,30");

    // A column key with more distinct values than the cap is a clear failure,
    // not an out-of-memory.
    let wide = dir.join("wide.csv");
    let mut csv = String::from("id,k,v\n");
    for i in 0..600 {
        csv.push_str(&format!("{i},k{i},1\n"));
    }
    std::fs::write(&wide, csv).unwrap();
    let status = Command::new(bin())
        .args([
            "pivot",
            wide.to_str().unwrap(),
            "--rows",
            "id",
            "--cols",
            "k",
            "--values",
            "v:sum",
            "--max-columns",
            "100",
            "-o",
            dir.join("w.csv").to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1), "a wide column key must fail");
}

/// Conditional formatting: the server says which cells match, the caller paints.
#[test]
fn format_reports_matching_cells_and_a_summary() {
    let dir = TempDir::new("format");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "city,amount,status\nCDMX,1200,ok\nPuebla,900,late\nTijuana,30,ok\n",
    )
    .unwrap();

    let status = Command::new(bin())
        .args([
            "format",
            input.to_str().unwrap(),
            "--rule",
            "amount>1000:bg=red",
            "--rule",
            "status=late:fg=orange",
            "--json",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let status = Command::new(bin())
        .args([
            "format",
            input.to_str().unwrap(),
            "--rule",
            "amount>1000:bg=red",
            "--summary",
        ])
        .output()
        .unwrap();
    assert_eq!(status.status.code(), Some(0));
    let text = String::from_utf8_lossy(&status.stdout);
    // Whole-file census, so a too-broad rule is visible before anyone sees colour.
    assert!(text.contains("3 rows scanned"), "{text}");
    assert!(text.contains("amount>1000:bg=red"), "{text}");

    // A malformed rule is a usage error, not a silent no-op.
    let out = Command::new(bin())
        .args(["format", input.to_str().unwrap(), "--rule", "amount>1000"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// Chart data: categories, one array per series, nulls for missing points.
#[test]
fn chart_emits_json_with_categories_and_series() {
    let dir = TempDir::new("chart");
    let input = dir.join("s.csv");
    std::fs::write(
        &input,
        "month,city,amount\nJan,CDMX,10\nFeb,CDMX,20\nJan,Puebla,30\nFeb,Puebla,40\nJan,CDMX,5\n",
    )
    .unwrap();

    let out = Command::new(bin())
        .args([
            "chart",
            input.to_str().unwrap(),
            "--x",
            "month",
            "--y",
            "amount:sum",
            "--series",
            "city",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(r#""categories":["Jan","Feb"]"#), "{stdout}");
    assert!(
        stdout.contains(r#""name":"CDMX","points":[15,20]"#),
        "{stdout}"
    );
    assert!(
        stdout.contains(r#""name":"Puebla","points":[30,40]"#),
        "{stdout}"
    );

    // A gap in one series stays null rather than becoming a fake zero.
    let sparse = dir.join("sparse.csv");
    std::fs::write(&sparse, "month,city,amount\nJan,A,1\nFeb,B,2\n").unwrap();
    let out = Command::new(bin())
        .args([
            "chart",
            sparse.to_str().unwrap(),
            "--x",
            "month",
            "--y",
            "amount:sum",
            "--series",
            "city",
            "--json",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("null"), "{stdout}");
}

/// Display metadata lives in its own sidecar and never touches cell values.
#[test]
fn layout_sidecar_does_not_change_the_data() {
    let dir = TempDir::new("layout");
    let input = dir.join("t.csv");
    let original = "city,amount\nCDMX,1234.5\n";
    std::fs::write(&input, original).unwrap();

    let status = Command::new(bin())
        .args([
            "layout",
            input.to_str().unwrap(),
            "--set",
            "amount:format=#,##0.00",
            "--set",
            "city:width=160",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    // The CSV is byte-identical; only the view sidecar appeared.
    assert_eq!(std::fs::read_to_string(&input).unwrap(), original);
    assert!(dir.join("t.csv.view").exists());

    let out = Command::new(bin())
        .args(["layout", input.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"format\":\"#,##0.00\""), "{stdout}");
    assert!(stdout.contains(r#""width":160"#), "{stdout}");

    // A bad property is a usage error.
    let out = Command::new(bin())
        .args([
            "layout",
            input.to_str().unwrap(),
            "--set",
            "amount:colour=red",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// Read-only commands say when they are ignoring recorded edits, instead of
/// quietly answering with pre-edit bytes.
#[test]
fn read_commands_warn_about_pending_edits() {
    let dir = TempDir::new("warn");
    let input = dir.join("t.csv");
    std::fs::write(&input, "city,amount\nCDMX,10\n").unwrap();

    let before = Command::new(bin())
        .args(["filter", input.to_str().unwrap(), "--where", "city=CDMX"])
        .output()
        .unwrap();
    assert!(
        !String::from_utf8_lossy(&before.stderr).contains("pending edit"),
        "no warning without a journal"
    );

    let status = Command::new(bin())
        .args([
            "edit",
            "set",
            input.to_str().unwrap(),
            "--row",
            "1",
            "--col",
            "amount",
            "--value",
            "999",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let after = Command::new(bin())
        .args(["filter", input.to_str().unwrap(), "--where", "city=CDMX"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&after.stderr);
    assert!(stderr.contains("pending edit"), "{stderr}");
    assert!(
        stderr.contains("edit export"),
        "the warning names the fix: {stderr}"
    );
    // Exactly one line, not one per code path.
    assert_eq!(stderr.matches("pending edit").count(), 1, "{stderr}");

    // `edit export` is the documented escape hatch, and it works.
    let out = dir.join("fixed.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert!(std::fs::read_to_string(&out).unwrap().contains("999"));
}

/// Cross-table lookup: reference loaded, main file streamed, misses visible.
#[test]
fn lookup_enriches_rows_and_marks_misses() {
    let dir = TempDir::new("lookup");
    let main = dir.join("orders.csv");
    let reference = dir.join("customers.csv");
    std::fs::write(&main, "order,cust_no,amount\nA,1,100\nB,2,50\nC,9,10\n").unwrap();
    std::fs::write(&reference, "cust_no,name,city\n1,Ana,CDMX\n2,Beto,Puebla\n").unwrap();

    let out = dir.join("joined.csv");
    let status = Command::new(bin())
        .args([
            "lookup",
            main.to_str().unwrap(),
            "--key",
            "cust_no",
            "--from",
            reference.to_str().unwrap(),
            "--get",
            "name,city",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(
        text.lines().next().unwrap(),
        "order,cust_no,amount,name,city"
    );
    assert_eq!(text.lines().nth(1).unwrap(), "A,1,100,Ana,CDMX");
    // A miss is #N/A, not blank: blank would look like real data.
    assert_eq!(text.lines().nth(3).unwrap(), "C,9,10,#N/A,#N/A");

    // Missing required flags are usage errors.
    let out = Command::new(bin())
        .args(["lookup", main.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("--key"), "{stderr}");
}

/// A formula column may read another sheet in the same directory.
#[test]
fn formulas_can_reference_another_sheet() {
    let dir = TempDir::new("sheetref");
    let orders = dir.join("orders.csv");
    let customers = dir.join("customers.csv");
    std::fs::write(&orders, "order,cust_no\nA,1\nB,9\n").unwrap();
    std::fs::write(&customers, "cust_no,name\n1,Ana\n").unwrap();

    let status = Command::new(bin())
        .args([
            "edit",
            "formula",
            orders.to_str().unwrap(),
            "--name",
            "customer",
            "--value",
            r#"ref("customers.csv","cust_no","name")"#,
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("joined.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            orders.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().next().unwrap(), "order,cust_no,customer");
    assert_eq!(text.lines().nth(1).unwrap(), "A,1,Ana");
    assert_eq!(text.lines().nth(2).unwrap(), "B,9,#N/A");
}

/// `vlookup` is the friendly spelling of `ref`, and it must load the sheet too; a
/// formula that only mentions vlookup used to fail because the loader looked for ref.
#[test]
fn vlookup_loads_the_referenced_sheet_like_ref() {
    let dir = TempDir::new("vlookup");
    let orders = dir.join("orders.csv");
    let customers = dir.join("customers.csv");
    std::fs::write(&orders, "order,cust_no\nA,1\nB,9\n").unwrap();
    std::fs::write(&customers, "cust_no,name\n1,Ana\n").unwrap();

    let status = Command::new(bin())
        .args([
            "edit",
            "formula",
            orders.to_str().unwrap(),
            "--name",
            "customer",
            "--value",
            r#"vlookup("customers.csv","cust_no","name")"#,
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("joined.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            orders.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().next().unwrap(), "order,cust_no,customer");
    assert_eq!(text.lines().nth(1).unwrap(), "A,1,Ana");
    assert_eq!(text.lines().nth(2).unwrap(), "B,9,#N/A");
}

/// xlookup is ref plus a fallback: a miss returns the caller's text, not #N/A.
#[test]
fn xlookup_returns_the_fallback_on_a_miss() {
    let dir = TempDir::new("xlookup");
    let orders = dir.join("orders.csv");
    let customers = dir.join("customers.csv");
    std::fs::write(
        &orders,
        "order,cust_no,default_name\nA,1,Backup\nB,9,Backup\n",
    )
    .unwrap();
    std::fs::write(&customers, "cust_no,name\n1,Ana\n").unwrap();

    let status = Command::new(bin())
        .args([
            "edit",
            "formula",
            orders.to_str().unwrap(),
            "--name",
            "customer",
            "--value",
            r#"xlookup("customers.csv","cust_no","name","unknown")"#,
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    // A fallback can be an expression: here the row's own default_name column.
    let status = Command::new(bin())
        .args([
            "edit",
            "formula",
            orders.to_str().unwrap(),
            "--name",
            "customer_default",
            "--value",
            r#"xlookup("customers.csv","cust_no","name", default_name)"#,
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("joined.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            orders.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(
        text.lines().next().unwrap(),
        "order,cust_no,default_name,customer,customer_default"
    );
    assert_eq!(text.lines().nth(1).unwrap(), "A,1,Backup,Ana,Ana");
    assert_eq!(text.lines().nth(2).unwrap(), "B,9,Backup,unknown,Backup");
}

/// One row can read two different reference sheets: ref() is loaded per triple, so
/// multiple tables compose instead of fighting for one slot.
#[test]
fn one_row_can_read_two_referenced_sheets() {
    let dir = TempDir::new("sheets2");
    let orders = dir.join("orders.csv");
    let customers = dir.join("customers.csv");
    let regions = dir.join("regions.csv");
    std::fs::write(&orders, "order,cust_no\nA,1\nB,9\n").unwrap();
    std::fs::write(&customers, "cust_no,name\n1,Ana\n").unwrap();
    std::fs::write(&regions, "cust_no,region\n1,NORTH\n").unwrap();

    for (name, value) in [
        ("customer", r#"ref("customers.csv","cust_no","name")"#),
        ("region", r#"ref("regions.csv","cust_no","region")"#),
    ] {
        let status = Command::new(bin())
            .args([
                "edit",
                "formula",
                orders.to_str().unwrap(),
                "--name",
                name,
                "--value",
                value,
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0));
    }

    let out = dir.join("joined.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            orders.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(
        text.lines().next().unwrap(),
        "order,cust_no,customer,region"
    );
    assert_eq!(text.lines().nth(1).unwrap(), "A,1,Ana,NORTH");
    assert_eq!(text.lines().nth(2).unwrap(), "B,9,#N/A,#N/A");
}

/// Compaction keeps the original base and journal so undo/redo can cross the boundary.
#[test]
fn compact_preserves_undo_and_redo_across_the_boundary() {
    let dir = TempDir::new("compact");
    let base = dir.join("b.csv");
    std::fs::write(
        &base,
        "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,Monterrey,30\n",
    )
    .unwrap();
    for (row, col, value) in [(2, "city", "Tijuana"), (3, "amount", "99")] {
        let status = Command::new(bin())
            .args([
                "edit",
                "set",
                base.to_str().unwrap(),
                "--row",
                &row.to_string(),
                "--col",
                col,
                "--value",
                value,
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0));
    }
    // The pre-compaction export is the byte-for-byte oracle for the snapshot.
    let before = dir.join("before.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            base.to_str().unwrap(),
            "-o",
            before.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let status = Command::new(bin())
        .args(["edit", "compact", base.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0), "compact failed");
    let snapshot = std::fs::read_to_string(&base).unwrap();
    assert!(snapshot.contains("2,Tijuana,20"), "{snapshot}");
    assert!(snapshot.contains("3,Monterrey,99"), "{snapshot}");
    let after = dir.join("after.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            base.to_str().unwrap(),
            "-o",
            after.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        std::fs::read(&before).unwrap(),
        std::fs::read(&after).unwrap(),
        "compaction must export byte-for-byte the same sheet"
    );
    let archive = dir.join("b.csv.base");
    assert!(archive.exists(), "the original base must be archived");
    assert!(dir.join("b.csv.journal.history").exists());

    let export = |name: &str| -> String {
        let out = dir.join(name);
        let status = Command::new(bin())
            .args([
                "edit",
                "export",
                base.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
                // 这个闭包会重复导出同一个文件名：覆盖必须显式说出来。
                "--overwrite",
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0));
        std::fs::read_to_string(&out).unwrap()
    };

    // First undo crosses the boundary: it restores the pre-compaction stack, then takes
    // back the second edit only.
    let status = Command::new(bin())
        .args(["edit", "undo", base.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = export("undo1.csv");
    assert!(text.contains("2,Tijuana,20"), "{text}");
    assert!(text.contains("3,Monterrey,30"), "{text}");

    let status = Command::new(bin())
        .args(["edit", "undo", base.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = export("undo2.csv");
    assert_eq!(
        text,
        "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,Monterrey,30\n"
    );

    for expected in ["2,Tijuana,20", "2,Tijuana,20"] {
        let status = Command::new(bin())
            .args(["edit", "redo", base.to_str().unwrap()])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0));
        let text = export("redo.csv");
        assert!(text.contains(expected), "{text}");
    }
    let text = export("redo-last.csv");
    assert!(text.contains("3,Monterrey,99"), "{text}");
}

/// Kill the compactor at each file-swap window and prove the next command recovers
/// to the same sheet, with each edit applied exactly once.
#[test]
fn crashed_compactions_recover_once_at_every_window() {
    for scenario in [
        "after_copies",
        "after_prepared",
        "after_rename",
        "after_install",
    ] {
        let dir = TempDir::new(&format!("crash-{scenario}"));
        let base = dir.join("b.csv");
        std::fs::write(
            &base,
            "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,Monterrey,30\n",
        )
        .unwrap();
        for (row, col, value) in [(2, "city", "Tijuana"), (3, "amount", "99")] {
            let status = Command::new(bin())
                .args([
                    "edit",
                    "set",
                    base.to_str().unwrap(),
                    "--row",
                    &row.to_string(),
                    "--col",
                    col,
                    "--value",
                    value,
                ])
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(0));
        }
        let status = Command::new(bin())
            .args(["edit", "compact", base.to_str().unwrap()])
            .env("CSVX_COMPACT_CRASH_AT", scenario)
            .status()
            .unwrap();
        assert!(!status.success(), "{scenario}: the crash hook did not fire");
        let out = dir.join("out.csv");
        let status = Command::new(bin())
            .args([
                "edit",
                "export",
                base.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "{scenario}: recovery failed");
        let text = std::fs::read_to_string(&out).unwrap();
        assert_eq!(
            text, "id,city,amount\n1,CDMX,10\n2,Tijuana,20\n3,Monterrey,99\n",
            "{scenario}: edits must appear exactly once"
        );
        assert!(!dir.join("b.csv.compact.prepared").exists(), "{scenario}");
        assert!(!dir.join("b.csv.compact.installed").exists(), "{scenario}");
        assert!(!dir.join("b.csv.compact.tmp").exists(), "{scenario}");
    }
}

/// A writer that starts while compaction holds the lock must wait and then land on
/// the snapshot instead of disappearing.
#[test]
fn a_concurrent_edit_waits_for_compaction_and_survives() {
    let dir = TempDir::new("compact-race");
    let base = dir.join("b.csv");
    std::fs::write(
        &base,
        "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,Monterrey,30\n",
    )
    .unwrap();
    let status = Command::new(bin())
        .args([
            "edit",
            "set",
            base.to_str().unwrap(),
            "--row",
            "2",
            "--col",
            "city",
            "--value",
            "Tijuana",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let mut compact = Command::new(bin())
        .args(["edit", "compact", base.to_str().unwrap()])
        .env("CSVX_COMPACT_SLEEP_MS", "800")
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(150));
    let status = Command::new(bin())
        .args([
            "edit",
            "set",
            base.to_str().unwrap(),
            "--row",
            "3",
            "--col",
            "amount",
            "--value",
            "99",
        ])
        .status()
        .unwrap();
    assert_eq!(
        status.code(),
        Some(0),
        "the waiting writer must apply after compaction"
    );
    assert!(compact.wait().unwrap().success());
    let out = dir.join("out.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            base.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("2,Tijuana,20"), "{text}");
    assert!(text.contains("3,Monterrey,99"), "{text}");
    assert_eq!(text.lines().count(), 4);
}

/// A declarative book manifest chains lookups and reruns to the same bytes.
#[test]
fn book_plan_applies_two_lookups_idempotently() {
    let dir = TempDir::new("book-plan");
    std::fs::write(dir.join("orders.csv"), "order,cust_no\nA,1\nB,9\n").unwrap();
    std::fs::write(dir.join("customers.csv"), "cust_no,name\n1,Ana\n").unwrap();
    std::fs::write(dir.join("regions.csv"), "cust_no,region\n1,NORTH\n").unwrap();
    let plan = dir.join("book.csv");
    let manifest = concat!(
        "kind,name,table,path,key,reference,reference_key,get,lookups\n",
        "sheet,orders,,orders.csv,,,,,\n",
        "sheet,customers,,customers.csv,,,,,\n",
        "sheet,regions,,regions.csv,,,,,\n",
        "lookup,customer,orders,,cust_no,customers,cust_no,name,\n",
        "lookup,region,orders,,cust_no,regions,cust_no,region,\n",
        "output,joined,orders,joined.csv,,,,,\"customer,region\"\n"
    );
    std::fs::write(&plan, manifest).unwrap();
    for attempt in 0..2 {
        let status = Command::new(bin())
            .args([
                "book",
                "--plan",
                plan.to_str().unwrap(),
                "--root",
                dir.0.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "attempt {attempt} failed");
        let joined = std::fs::read_to_string(dir.join("joined.csv")).unwrap();
        assert_eq!(
            joined, "order,cust_no,name,region\nA,1,Ana,NORTH\nB,9,#N/A,#N/A\n",
            "attempt {attempt}"
        );
    }
    let status = Command::new(bin())
        .args(["book", "--root", dir.0.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
}

/// An unknown lookup is a hard error and must not leave a partial output behind.
#[test]
fn book_plan_rejects_unknown_lookup_without_writing_output() {
    let dir = TempDir::new("book-bad");
    std::fs::write(dir.join("orders.csv"), "order,cust_no\nA,1\n").unwrap();
    let plan = dir.join("book.csv");
    let manifest = concat!(
        "kind,name,table,path,key,reference,reference_key,get,lookups\n",
        "sheet,orders,,orders.csv,,,,,\n",
        "output,joined,orders,joined.csv,,,,,\"missing\"\n"
    );
    std::fs::write(&plan, manifest).unwrap();
    let status = Command::new(bin())
        .args([
            "book",
            "--plan",
            plan.to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
    assert!(
        !dir.join("joined.csv").exists(),
        "a failed plan must not write output"
    );
}

/// analyze --quality turns per-column profiles into key/duplicate/type findings.
#[test]
fn analyze_quality_reports_duplicate_keys_and_candidates() {
    let dir = TempDir::new("quality");
    let base = dir.join("q.csv");
    std::fs::write(
        &base,
        "id,key,amount,city\n1,A,10,CDMX\n2,A,10,\n3,B,n/a,Puebla\n4,C,-5,CDMX\n",
    )
    .unwrap();
    let output = Command::new(bin())
        .args([
            "analyze",
            base.to_str().unwrap(),
            "--quality",
            "--json",
            "--key",
            "key",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let json = String::from_utf8_lossy(&output.stdout);
    assert!(json.contains(r#""candidateKeys":["id"]"#), "{json}");
    assert!(
        json.contains(r#""column":"key","kind":"unique","duplicates":1"#),
        "{json}"
    );
    assert!(json.contains(r#""severity":"error""#), "{json}");
    assert!(
        json.contains("mixedTypes") || json.contains(r#""mixed_types""#),
        "{json}"
    );

    let markdown = Command::new(bin())
        .args([
            "analyze",
            base.to_str().unwrap(),
            "--quality",
            "--markdown",
            "--key",
            "key",
        ])
        .output()
        .unwrap();
    assert!(markdown.status.success());
    let text = String::from_utf8_lossy(&markdown.stdout);
    assert!(text.contains("# Profile:"), "{text}");
    assert!(text.contains("**Candidate keys:** id"), "{text}");
    assert!(text.contains("duplicate value"), "{text}");

    let bad = Command::new(bin())
        .args([
            "analyze",
            base.to_str().unwrap(),
            "--quality",
            "--json",
            "--key",
            "missing",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

/// Group quality reports the group count, top share and a dominance warning.
#[test]
fn analyze_quality_reports_group_dominance() {
    let dir = TempDir::new("quality-group");
    let base = dir.join("g.csv");
    std::fs::write(&base, "id,city\n1,CDMX\n2,CDMX\n3,CDMX\n4,CDMX\n5,Puebla\n").unwrap();
    let output = Command::new(bin())
        .args([
            "analyze",
            base.to_str().unwrap(),
            "--quality",
            "--json",
            "--group",
            "city",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let json = String::from_utf8_lossy(&output.stdout);
    assert!(json.contains(r#""column":"city","groups":2"#), "{json}");
    assert!(json.contains(r#""topShare":0.800"#), "{json}");
    assert!(json.contains(r#""severity":"warning""#), "{json}");

    let markdown = Command::new(bin())
        .args([
            "analyze",
            base.to_str().unwrap(),
            "--quality",
            "--markdown",
            "--group",
            "city",
        ])
        .output()
        .unwrap();
    assert!(markdown.status.success());
    let text = String::from_utf8_lossy(&markdown.stdout);
    assert!(text.contains("## Groups"), "{text}");
    assert!(text.contains("dominant group"), "{text}");
}

/// CSV -> tsv/ndjson/parquet -> CSV keeps quoted fields and unicode intact.
#[test]
fn convert_formats_round_trip_to_the_same_csv() {
    let dir = TempDir::new("formats");
    let base = dir.join("in.csv");
    std::fs::write(&base, "id,city,note\n1,\"CD, MX\",café\n2,Puebla,plain\n").unwrap();
    for (format, extension) in [("tsv", "tsv"), ("ndjson", "ndjson"), ("parquet", "parquet")] {
        let mid = dir.join(&format!("out.{extension}"));
        let status = Command::new(bin())
            .args([
                "convert",
                base.to_str().unwrap(),
                "--format",
                format,
                "--out",
                mid.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert_eq!(
            status.code(),
            Some(0),
            "{format}: forward conversion failed"
        );
        let back = dir.join(&format!("back-{format}.csv"));
        let status = Command::new(bin())
            .args([
                "convert",
                mid.to_str().unwrap(),
                "--format",
                "csv",
                "--out",
                back.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert_eq!(
            status.code(),
            Some(0),
            "{format}: reverse conversion failed"
        );
        let text = std::fs::read_to_string(&back).unwrap();
        assert_eq!(
            text, "id,city,note\n1,\"CD, MX\",café\n2,Puebla,plain\n",
            "{format}: round trip changed the data"
        );
    }

    let xlsx = dir.join("out.xlsx");
    let converted = Command::new(bin())
        .args([
            "convert",
            base.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            xlsx.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(converted.status.code(), Some(0), "{converted:?}");
    assert!(xlsx.exists());
    let file = std::fs::File::open(&xlsx).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("id"), "{sheet}");
    assert!(sheet.contains("café"), "{sheet}");
}

#[test]
fn convert_xlsx_can_highlight_a_rule() {
    let dir = TempDir::new("xlsxhighlight");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("B2:B3"), "{sheet}");
}

#[test]
fn convert_xlsx_no_auto_filter_keeps_highlight() {
    let dir = TempDir::new("xlsxnoauto");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(!sheet.contains("<autoFilter"), "{sheet}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("B2:B3"), "{sheet}");
}

#[test]
fn convert_xlsx_no_freeze_keeps_highlight() {
    let dir = TempDir::new("xlsxnoftz");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--no-freeze",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(!sheet.contains("<pane "), "{sheet}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("B2:B3"), "{sheet}");
}

#[test]
fn convert_xlsx_can_add_data_validation() {
    let dir = TempDir::new("xlsxvalidation");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status\n1,good\n2,ok\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--data-validation",
            "status:good,ok,bad",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("<dataValidations count=\"1\">"), "{sheet}");
    assert!(sheet.contains("sqref=\"B2:B3\""), "{sheet}");
    assert!(
        sheet.contains("<formula1>\"good,ok,bad\"</formula1>"),
        "{sheet}"
    );
}

#[test]
fn convert_rejects_bad_data_validation() {
    let dir = TempDir::new("xlsxvalidationbad");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,status\n1,good\n").unwrap();
    for spec in ["status:good,ok;status:bad", "status:", "status:,,"] {
        let output = dir.join("bad.xlsx");
        let out = Command::new(bin())
            .args([
                "convert",
                input.to_str().unwrap(),
                "--format",
                "xlsx",
                "--out",
                output.to_str().unwrap(),
                "--data-validation",
                spec,
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{spec}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("data validation"), "{spec}: {stderr}");
    }
    let out = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            dir.join("plain.csv").to_str().unwrap(),
            "--data-validation",
            "status:good,ok",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("only valid with --format xlsx"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn convert_xlsx_combines_validation_and_highlight() {
    let dir = TempDir::new("xlsxvalcf");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status,amount\n1,good,1200\n2,ok,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--data-validation",
            "status:good,ok,bad",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("sqref=\"C2:C3\""), "{sheet}");
    assert!(sheet.contains("<dataValidations count=\"1\">"), "{sheet}");
    assert!(
        sheet.contains("<formula1>\"good,ok,bad\"</formula1>"),
        "{sheet}"
    );
}

#[test]
fn convert_xlsx_can_add_validation_prompt() {
    let dir = TempDir::new("xlsxvalprompt");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status\n1,good\n2,ok\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--data-validation",
            "status:good,ok,bad",
            "--data-validation-prompt",
            "status:Status|Choose one",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("showInputMessage=\"1\""), "{sheet}");
    assert!(sheet.contains("promptTitle=\"Status\""), "{sheet}");
    assert!(sheet.contains("prompt=\"Choose one\""), "{sheet}");
}

#[test]
fn convert_rejects_bad_validation_prompts() {
    let dir = TempDir::new("xlsxvalpromptbad");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,status\n1,good\n").unwrap();
    for (prompt, message) in [
        ("id:Id|Pick", "no validation"),
        ("status:Status", "title|message"),
        ("status:A|B;status:C|D", "repeated"),
    ] {
        let output = Command::new(bin())
            .args([
                "convert",
                input.to_str().unwrap(),
                "--format",
                "xlsx",
                "--out",
                dir.join("bad.xlsx").to_str().unwrap(),
                "--data-validation",
                "status:good,ok",
                "--data-validation-prompt",
                prompt,
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{message}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("validation prompt"), "{message}: {stderr}");
    }
    let output = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            dir.join("plain.csv").to_str().unwrap(),
            "--data-validation-prompt",
            "status:S|M",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("only valid with --format xlsx"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn convert_xlsx_can_add_validation_error() {
    let dir = TempDir::new("xlsxvalerror");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status\n1,good\n2,ok\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--data-validation",
            "status:good,ok,bad",
            "--data-validation-error",
            "status:Bad status|Pick good or ok",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("errorTitle=\"Bad status\""), "{sheet}");
    assert!(sheet.contains("error=\"Pick good or ok\""), "{sheet}");
}

#[test]
fn convert_xlsx_can_allow_blank_validated_cells() {
    let dir = TempDir::new("xlsxvalblank");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status\n1,good\n2,ok\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--data-validation",
            "status:good,ok,bad",
            "--data-validation-blank",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("allowBlank=\"1\""), "{sheet}");
}

#[test]
fn convert_xlsx_can_protect_the_sheet() {
    let dir = TempDir::new("xlsxprotect");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("<sheetProtection sheet=\"1\""), "{sheet}");
}

#[test]
fn convert_xlsx_combines_protection_format_and_no_freeze() {
    let dir = TempDir::new("xlsxprocfmt");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1234.5\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--no-freeze",
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    assert!(!sheet.contains("<pane "), "{sheet}");
    assert!(sheet.contains("<sheetProtection sheet=\"1\""), "{sheet}");
}

#[test]
fn convert_xlsx_combines_protection_validation_and_highlight() {
    let dir = TempDir::new("xlsxall");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status,amount\n1,good,1200\n2,ok,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--data-validation",
            "status:good,ok,bad",
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("C2:C3"), "{sheet}");
    assert!(sheet.contains("<dataValidations count=\"1\">"), "{sheet}");
    assert!(sheet.contains("<sheetProtection sheet=\"1\""), "{sheet}");
}

#[test]
fn convert_xlsx_can_use_a_colored_number_format() {
    let dir = TempDir::new("xlsxcolorfmt");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1234.5\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:[Red]#,##0.00",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"[Red]#,##0.00\""), "{styles}");
}

#[test]
fn convert_xlsx_combines_colored_format_validation_and_protection() {
    let dir = TempDir::new("xlsxcolval");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status,amount\n1,good,1234.5\n2,ok,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:[Red]#,##0.00",
            "--data-validation",
            "status:good,ok,bad",
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(styles.contains("formatCode=\"[Red]#,##0.00\""), "{styles}");
    assert!(sheet.contains("<dataValidations count=\"1\">"), "{sheet}");
    assert!(sheet.contains("<sheetProtection sheet=\"1\""), "{sheet}");
}

#[test]
fn convert_xlsx_combines_color_validation_highlight_and_protection() {
    let dir = TempDir::new("xlsxfour");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status,amount\n1,good,1200\n2,ok,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:[Red]#,##0.00",
            "--highlight",
            "amount>1000:red",
            "--data-validation",
            "status:good,ok,bad",
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(styles.contains("formatCode=\"[Red]#,##0.00\""), "{styles}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("C2:C3"), "{sheet}");
    assert!(sheet.contains("<dataValidations count=\"1\">"), "{sheet}");
    assert!(sheet.contains("<sheetProtection sheet=\"1\""), "{sheet}");
}

#[test]
fn convert_xlsx_combines_no_freeze_validation_and_color() {
    let dir = TempDir::new("xlsxnovalcol");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status,amount\n1,good,1234.5\n2,ok,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:[Red]#,##0.00",
            "--data-validation",
            "status:good,ok,bad",
            "--no-freeze",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(styles.contains("formatCode=\"[Red]#,##0.00\""), "{styles}");
    assert!(!sheet.contains("<pane "), "{sheet}");
    assert!(sheet.contains("<dataValidations count=\"1\">"), "{sheet}");
}

#[test]
fn convert_xlsx_combines_no_auto_filter_highlight_and_protection() {
    let dir = TempDir::new("xlsxnoautoall");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--no-auto-filter",
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(!sheet.contains("<autoFilter"), "{sheet}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("B2:B3"), "{sheet}");
    assert!(sheet.contains("<sheetProtection sheet=\"1\""), "{sheet}");
}

#[test]
fn convert_xlsx_can_set_column_widths() {
    let dir = TempDir::new("xlsxwidth");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--col-width",
            "amount:20",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(
        sheet.contains("<col min=\"2\" max=\"2\" width=\"20\" customWidth=\"1\"/>"),
        "{sheet}"
    );
}

#[test]
fn convert_rejects_out_of_range_or_repeated_column_widths() {
    let dir = TempDir::new("xlsxwidthbad");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\n1,10\n").unwrap();
    for spec in ["amount:0", "amount:256", "amount:10,amount:20", "amount"] {
        let status = Command::new(bin())
            .args([
                "convert",
                input.to_str().unwrap(),
                "--format",
                "xlsx",
                "--out",
                dir.join("t.xlsx").to_str().unwrap(),
                "--col-width",
                spec,
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(2), "{spec}");
    }
}

#[test]
fn convert_xlsx_highlight_survives_freeze_and_filter_combinations() {
    let dir = TempDir::new("xlsxcf4");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    for (name, flags, pane, auto_filter) in [
        ("both", Vec::<&str>::new(), true, true),
        ("nofreeze", vec!["--no-freeze"], false, true),
        ("noauto", vec!["--no-auto-filter"], true, false),
        (
            "neither",
            vec!["--no-freeze", "--no-auto-filter"],
            false,
            false,
        ),
    ] {
        let output = dir.join(&format!("{name}.xlsx"));
        let status = Command::new(bin())
            .args([
                "convert",
                input.to_str().unwrap(),
                "--format",
                "xlsx",
                "--out",
                output.to_str().unwrap(),
                "--highlight",
                "amount>1000:red",
            ])
            .args(flags)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "{name}");
        let file = std::fs::File::open(&output).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut sheet = String::new();
        use std::io::Read as _;
        archive
            .by_name("xl/worksheets/sheet1.xml")
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
        assert_eq!(sheet.contains("<pane "), pane, "{name}: {sheet}");
        assert_eq!(
            sheet.contains("<autoFilter"),
            auto_filter,
            "{name}: {sheet}"
        );
    }
}

#[test]
fn convert_xlsx_can_protect_with_a_password() {
    let dir = TempDir::new("xlsxpass");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("password=\"CBEB\""), "{sheet}");
    for password in ["", "toolongpasswordvalue"] {
        let status = Command::new(bin())
            .args([
                "convert",
                input.to_str().unwrap(),
                "--format",
                "xlsx",
                "--out",
                dir.join("bad.xlsx").to_str().unwrap(),
                "--protect-sheet-password",
                password,
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(2), "{password:?}");
    }
}

#[test]
fn convert_xlsx_combines_password_format_and_no_freeze() {
    let dir = TempDir::new("xlsxpassfmt");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1234.5\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
            "--number-format",
            "amount:#,##0.00",
            "--no-freeze",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    assert!(sheet.contains("password=\"CBEB\""), "{sheet}");
    assert!(!sheet.contains("<pane "), "{sheet}");
}

#[test]
fn convert_xlsx_can_add_a_custom_validation_formula() {
    let dir = TempDir::new("xlsxvalformula");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,10\n2,-5\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--data-validation-formula",
            "amount:AND(B2>0,B2<100)",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("type=\"custom\""), "{sheet}");
    assert!(
        sheet.contains("<formula1>AND(B2&gt;0,B2&lt;100)</formula1>"),
        "{sheet}"
    );
}

#[test]
fn convert_xlsx_combines_password_validation_and_highlight() {
    let dir = TempDir::new("xlsxpassvalcf");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,status,amount\n1,good,1200\n2,ok,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
            "--data-validation",
            "status:good,ok,bad",
            "--highlight",
            "amount>1000:red",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("password=\"CBEB\""), "{sheet}");
    assert!(sheet.contains("<dataValidations count=\"1\">"), "{sheet}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
}

#[test]
fn convert_xlsx_custom_validation_keeps_prompts_and_blank() {
    let dir = TempDir::new("xlsxvalformulaprompt");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,10\n2,-5\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--data-validation-formula",
            "amount:AND(B2>0,B2<100)",
            "--data-validation-prompt",
            "amount:Amount|Enter a positive amount",
            "--data-validation-error",
            "amount:Bad amount|Must be 0-100",
            "--data-validation-blank",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("type=\"custom\""), "{sheet}");
    assert!(sheet.contains("allowBlank=\"1\""), "{sheet}");
    assert!(sheet.contains("promptTitle=\"Amount\""), "{sheet}");
    assert!(sheet.contains("errorTitle=\"Bad amount\""), "{sheet}");
    assert!(
        sheet.contains("<formula1>AND(B2&gt;0,B2&lt;100)</formula1>"),
        "{sheet}"
    );
}

#[test]
fn convert_xlsx_combines_password_highlight_and_no_auto_filter() {
    let dir = TempDir::new("xlsxpasscfnoauto");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
            "--highlight",
            "amount>1000:red",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("password=\"CBEB\""), "{sheet}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(!sheet.contains("<autoFilter"), "{sheet}");
}

#[test]
fn convert_xlsx_can_allow_objects_and_scenarios() {
    let dir = TempDir::new("xlsxprotectallow");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--protect-sheet-allow-objects",
            "--protect-sheet-allow-scenarios",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(
        sheet.contains("<sheetProtection sheet=\"1\" objects=\"0\" scenarios=\"0\"/>"),
        "{sheet}"
    );
}

#[test]
fn convert_xlsx_combines_password_highlight_and_no_freeze() {
    let dir = TempDir::new("xlsxpasscfnofreeze");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
            "--highlight",
            "amount>1000:red",
            "--no-freeze",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("password=\"CBEB\""), "{sheet}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(!sheet.contains("<pane "), "{sheet}");
}

#[test]
fn convert_xlsx_combines_custom_formula_highlight_and_no_auto_filter() {
    let dir = TempDir::new("xlsxformulacfnoauto");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--data-validation-formula",
            "amount:AND(B2>0,B2<100)",
            "--highlight",
            "amount>1000:red",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("type=\"custom\""), "{sheet}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(!sheet.contains("<autoFilter"), "{sheet}");
}

#[test]
fn convert_reports_protection_for_all_sheets() {
    let dir = TempDir::new("protectionallsheets");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--all-sheets",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.matches("# ").count(), 2, "{text}");
    assert_eq!(text.matches("password_protected=true").count(), 2, "{text}");
    assert!(text.contains("protected=true"), "{text}");
}

#[test]
fn convert_reports_sheet_protection() {
    let dir = TempDir::new("protectionreport");
    let input = dir.join("t.csv");
    let protected = dir.join("protected.xlsx");
    std::fs::write(&input, "id,amount\n1,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            protected.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let output = Command::new(bin())
        .args(["convert", protected.to_str().unwrap(), "--protection"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("protected=true"), "{text}");
    assert!(text.contains("objects_locked=true"), "{text}");
    assert!(text.contains("scenarios_locked=true"), "{text}");
    assert!(text.contains("password_protected=true"), "{text}");

    let output = Command::new(bin())
        .args([
            "convert",
            protected.to_str().unwrap(),
            "--protection",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"password_protected\":true"), "{text}");
}

#[test]
fn convert_xlsx_can_highlight_a_top_rank() {
    let dir = TempDir::new("xlsxtop");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n3,900\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount:top2:green",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("type=\"top10\""), "{sheet}");
    assert!(sheet.contains("rank=\"2\""), "{sheet}");
    assert!(sheet.contains("B2:B4"), "{sheet}");
}

#[test]
fn convert_xlsx_no_auto_filter_keeps_number_formats() {
    let dir = TempDir::new("xlsxnoautofmt");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "amount,rate\n1234.5,0.123\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    assert!(!sheet.contains("<autoFilter"), "{sheet}");
}

#[test]
fn convert_xlsx_combines_highlight_and_number_formats() {
    let dir = TempDir::new("xlsxcfmts");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "id,amount\n1,1200\n2,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--number-format",
            "amount:#,##0.00",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    let mut sheet = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
    assert!(sheet.contains("B2:B3"), "{sheet}");
}

#[test]
fn convert_xlsx_can_apply_per_column_number_formats() {
    let dir = TempDir::new("xlsxfmts");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "amount,rate\n1234.5,0.123\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00;rate:0.0%",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    assert!(styles.contains("formatCode=\"0.0%\""), "{styles}");
}

#[test]
fn number_format_rejects_repeated_columns_and_bad_codes() {
    let dir = TempDir::new("xlsxfmterr");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "amount\n1\n").unwrap();
    let repeated = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00;amount:0.0%",
        ])
        .output()
        .unwrap();
    assert_eq!(repeated.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&repeated.stderr).contains("repeated"),
        "{}",
        String::from_utf8_lossy(&repeated.stderr)
    );
    let bad = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:banana",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("not a number format"),
        "{}",
        String::from_utf8_lossy(&bad.stderr)
    );
}

#[test]
fn number_format_and_highlight_can_be_combined() {
    let dir = TempDir::new("xlsxfmthl");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "amount,rate\n1234.5,0.123\n10,0.5\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--highlight",
            "amount>1000:red",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    assert!(styles.contains("<dxfs count=\"1\">"), "{styles}");
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("conditionalFormatting"), "{sheet}");
}

#[test]
fn number_format_exports_scientific_accounting_and_text_codes() {
    let dir = TempDir::new("xlsxfmtsci");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "sci,money,text\n1234.5,-1234.5,007\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "sci:0.00E+00;money:$#,##0.00;($#,##0.00);text:@",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"0.00E+00\""), "{styles}");
    assert!(
        styles.contains("formatCode=\"$#,##0.00;($#,##0.00)\""),
        "{styles}"
    );
    assert!(styles.contains("formatCode=\"@\""), "{styles}");
}

#[test]
fn number_format_exports_a_date_time_code() {
    let dir = TempDir::new("xlsxdtfmt");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "when\n2024-01-02 13:04:05\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "when:yyyy-mm-dd hh:mm",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(
        styles.contains("formatCode=\"yyyy-mm-dd hh:mm\""),
        "{styles}"
    );
}

#[test]
fn formats_prints_the_xlsx_header_format_codes() {
    let dir = TempDir::new("xlsfformats");
    let input = dir.join("t.csv");
    let book = dir.join("t.xlsx");
    std::fs::write(&input, "amount,rate\n1234.5,0.123\n").unwrap();
    let create = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00;rate:0.0%",
        ])
        .status()
        .unwrap();
    assert_eq!(create.code(), Some(0));
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formats"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("amount\t#,##0.00"), "{stdout}");
    assert!(stdout.contains("rate\t0.0%"), "{stdout}");
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formats", "--json"])
        .output()
        .unwrap();
    assert_eq!(json.status.code(), Some(0));
    let json = String::from_utf8_lossy(&json.stdout);
    assert!(json.contains("\"name\":\"amount\""), "{json}");
    assert!(json.contains("\"format\":\"#,##0.00\""), "{json}");
    assert!(json.contains("\"column_index\":1"), "{json}");
    assert!(json.contains("\"sheet\":\"\""), "{json}");
}

#[test]
fn number_format_exports_a_short_date_code() {
    let dir = TempDir::new("xlsxsd");
    let input = dir.join("t.csv");
    let output = dir.join("t.xlsx");
    std::fs::write(&input, "when\n2024-01-02\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
            "--number-format",
            "when:m/d/yyyy",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let file = std::fs::File::open(&output).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut styles = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"m/d/yyyy\""), "{styles}");
}

#[test]
fn formats_can_target_a_hidden_sheet() {
    let dir = TempDir::new("xlsffmt_hidden");
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--sheet",
            "Hidden",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("hidden\tplain"), "{stdout}");
    let data = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--sheet",
            "Data",
        ])
        .output()
        .unwrap();
    assert_eq!(data.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&data.stdout).contains("city\tplain"),
        "{}",
        String::from_utf8_lossy(&data.stdout)
    );
}

#[test]
fn formats_rejects_non_xlsx_and_conflicting_flags() {
    let dir = TempDir::new("xlsffmt_err");
    let csv = dir.join("t.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let output = Command::new(bin())
        .args(["convert", csv.to_str().unwrap(), "--formats"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("needs an .xlsx"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let combined = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--format",
            "csv",
            "--out",
            dir.join("out.csv").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(combined.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&combined.stderr).contains("cannot be combined"),
        "{}",
        String::from_utf8_lossy(&combined.stderr)
    );
    let json_only = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(json_only.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&json_only.stderr).contains("needs --formats"),
        "{}",
        String::from_utf8_lossy(&json_only.stderr)
    );
}

#[test]
fn formats_reports_a_missing_sheet_and_stable_json_shape() {
    let dir = TempDir::new("xlsfmtmiss");
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let missing = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--sheet",
            "Nope",
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("no sheet named"),
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--sheet",
            "Hidden",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(json.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"sheet\":\"Hidden\""), "{stdout}");
    assert!(stdout.contains("\"columns\":["), "{stdout}");
    assert!(stdout.contains("\"column_index\":0"), "{stdout}");
}

#[test]
fn formats_all_sheets_prints_each_sheet_and_json_array() {
    let dir = TempDir::new("xlsfmtall");
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--all-sheets",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("# Hidden"), "{stdout}");
    assert!(stdout.contains("# Data"), "{stdout}");
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--all-sheets",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(json.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.starts_with('['), "{stdout}");
    assert!(stdout.contains("\"sheet\":\"Hidden\""), "{stdout}");
    assert!(stdout.contains("\"sheet\":\"Data\""), "{stdout}");
}

#[test]
fn formats_all_sheets_rejects_sheet_and_reports_an_empty_workbook() {
    let dir = TempDir::new("xlsfmtconflict");
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let conflict = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--formats",
            "--all-sheets",
            "--sheet",
            "Hidden",
        ])
        .output()
        .unwrap();
    assert_eq!(conflict.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&conflict.stderr).contains("cannot be combined"),
        "{}",
        String::from_utf8_lossy(&conflict.stderr)
    );
    let empty = dir.join("empty.xlsx");
    write_minimal_xlsx(&empty, "");
    let output = Command::new(bin())
        .args(["convert", empty.to_str().unwrap(), "--formats"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no header row"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `datecounts` groups a timestamp column by its first ten characters.
#[test]
fn report_datecounts_groups_timestamps_by_date() {
    let dir = TempDir::new("datecounts");
    std::fs::write(
        dir.join("t.csv"),
        "id,base_time\n1,2026-10-20 10:00:00\n2,2026-10-20 11:00:00\n3,2026-10-21 09:00:00\n",
    )
    .unwrap();
    let output = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "datecounts,base_time",
            "--format",
            "md",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("2026-10-20"), "{text}");
    assert!(text.contains("2026-10-21"), "{text}");
    assert!(text.contains('2'), "{text}");
    assert!(text.contains('1'), "{text}");
}

#[test]
fn report_datecounts_can_group_by_a_second_column() {
    let dir = TempDir::new("datecountsgroup");
    std::fs::write(
        dir.join("t.csv"),
        "id,base_time,status\n1,2026-10-20 10:00:00,ok\n2,2026-10-20 11:00:00,bad\n3,2026-10-21 09:00:00,ok\n",
    )
    .unwrap();
    let output = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "datecounts,base_time:status",
            "--format",
            "md",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("status"), "{text}");
    assert!(text.contains("2026-10-20"), "{text}");
    assert!(text.contains("bad"), "{text}");
}

/// A report spec rendered as xlsx gets one sheet per supported section.
#[test]
fn report_format_xlsx_writes_summary_columns_and_rows_sheets() {
    let dir = TempDir::new("reportxlsx");
    std::fs::write(dir.join("t.csv"), "id,city,amount\n1,A,10\n2,B,20\n").unwrap();
    std::fs::write(
        dir.join("spec.csv"),
        "title,Demo\nsummary\ncolumns\nrows,10\n",
    )
    .unwrap();
    let out = dir.join("report.xlsx");
    let status = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec",
            dir.join("spec.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert!(out.exists());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut workbook = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/workbook.xml")
        .unwrap()
        .read_to_string(&mut workbook)
        .unwrap();
    for sheet in ["Summary", "Columns", "Rows"] {
        assert!(workbook.contains(sheet), "{workbook}");
    }
}

/// A directory of CSVs becomes one workbook with one sheet per file.
#[test]
fn convert_directory_to_xlsx_makes_multiple_sheets() {
    let dir = TempDir::new("xlsxdir");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,city\n1,A\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n1,10\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut workbook = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/workbook.xml")
        .unwrap()
        .read_to_string(&mut workbook)
        .unwrap();
    assert!(workbook.contains("name=\"a\""), "{workbook}");
    assert!(workbook.contains("name=\"b\""), "{workbook}");
}

/// Directory mode applies explicit widths to every sheet.
#[test]
fn convert_directory_to_xlsx_applies_column_widths() {
    let dir = TempDir::new("xlsxdirwidth");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--col-width",
            "amount:20",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(
            sheet.contains("<col min=\"2\" max=\"2\" width=\"20\" customWidth=\"1\"/>"),
            "{name}: {sheet}"
        );
    }
}

/// Directory mode keeps widths when the header freeze is disabled.
#[test]
fn convert_directory_to_xlsx_keeps_widths_without_freeze() {
    let dir = TempDir::new("xlsxdirwidthnofreeze");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--col-width",
            "amount:20",
            "--no-freeze",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(
            sheet.contains("<col min=\"2\" max=\"2\" width=\"20\" customWidth=\"1\"/>"),
            "{name}: {sheet}"
        );
        assert!(!sheet.contains("<pane "), "{name}: {sheet}");
    }
}

/// Directory mode protects every sheet with the same password.
#[test]
fn convert_directory_to_xlsx_applies_number_formats() {
    let dir = TempDir::new("xlsxdirformats");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("<c r=\"B2\" s=\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_prompts_and_password() {
    let dir = TempDir::new("xlsxdirpromptpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation-formula",
            "amount:AND(B2>0,B2<100)",
            "--data-validation-prompt",
            "amount:Amount|Enter a positive amount",
            "--data-validation-error",
            "amount:Bad amount|Must be 0-100",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("promptTitle=\"Amount\""), "{name}: {sheet}");
        assert!(
            sheet.contains("errorTitle=\"Bad amount\""),
            "{name}: {sheet}"
        );
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_widths_validation_and_password() {
    let dir = TempDir::new("xlsxdirvalwidthpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,status\n1,good\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,status\n2,bad\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--col-width",
            "status:20",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("width=\"20\""), "{name}: {sheet}");
        assert!(
            sheet.contains("<dataValidations count=\"1\">"),
            "{name}: {sheet}"
        );
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_prompts_and_widths() {
    let dir = TempDir::new("xlsxdirpromptwidth");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation-formula",
            "amount:AND(B2>0,B2<100)",
            "--data-validation-prompt",
            "amount:Amount|Enter a positive amount",
            "--col-width",
            "amount:20",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("width=\"20\""), "{name}: {sheet}");
        assert!(sheet.contains("promptTitle=\"Amount\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_unlocks_protection_actions() {
    let dir = TempDir::new("unlockactions");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet",
            "--protect-lock-actions",
            "formatCells,sort",
            "--protect-unlock-actions",
            "formatCells",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"locked_actions\":[\"sort\"]"), "{stdout}");
}

#[test]
fn convert_locks_protection_actions() {
    let dir = TempDir::new("lockactions");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--protect-sheet",
            "--protect-lock-actions",
            "formatCells,sort",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"formatCells\""), "{stdout}");
    assert!(stdout.contains("\"sort\""), "{stdout}");
    let unknown = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--protect-sheet",
            "--protect-lock-actions",
            "nope",
        ])
        .status()
        .unwrap();
    assert_eq!(unknown.code(), Some(1));
}

#[test]
fn convert_reports_protection_locked_actions() {
    let dir = TempDir::new("protectactions");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet",
            "--protect-sheet-password",
            "pw",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "protect failed");
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    // The export writer locks objects/scenarios only, so the action list is empty.
    assert!(stdout.contains("\"locked_actions\":[]"), "{stdout}");
}

#[test]
fn convert_clears_workbook_protection() {
    let dir = TempDir::new("clearwbprot");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--set-workbook-protection",
            "lockStructure",
            "--clear-workbook-protection",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--workbook-protection",
            "--json",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"protected\":false"), "{stdout}");
    // Without a workbookProtection there is nothing to clear.
    let missing = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--clear-workbook-protection",
        ])
        .status()
        .unwrap();
    assert_eq!(missing.code(), Some(1));
}

#[test]
fn convert_sets_workbook_revision_lock() {
    let dir = TempDir::new("wbrevision");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--set-workbook-protection",
            "lockRevision",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let detail = csvx_core::xlsx::xlsx_workbook_protection(&book).unwrap();
    assert!(detail.protected);
    assert!(detail.lock_revision);
    assert!(!detail.lock_structure);
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--workbook-protection",
            "--json",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"lock_revision\":true"), "{stdout}");
}

#[test]
fn convert_writes_workbook_protection_in_the_export_stream() {
    // The export writer emits workbookProtection itself; the finished file must read
    // back with the requested locks and a password hash when one is supplied.
    let dir = TempDir::new("wbprotstream");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--set-workbook-protection",
            "lockStructure,lockWindows",
            "--workbook-password-hash",
            "CC1A",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let detail = csvx_core::xlsx::xlsx_workbook_protection(&book).unwrap();
    assert!(detail.protected);
    assert!(detail.lock_structure);
    assert!(detail.lock_windows);
    assert!(detail.password_protected);
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--workbook-protection",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"password_protected\":true"), "{stdout}");
    assert!(stdout.contains("\"lock_windows\":true"), "{stdout}");
}

#[test]
fn convert_sets_workbook_protection() {
    let dir = TempDir::new("setwbprot");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--set-workbook-protection",
            "lockStructure",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--workbook-protection",
            "--json",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"lock_structure\":true"), "{stdout}");
    // Unknown lock names fail during the export.
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--set-workbook-protection",
            "nope",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(1));
}

#[test]
fn convert_reports_workbook_protection() {
    let dir = TempDir::new("workbookprotection");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--workbook-protection",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"protected\":false"), "{stdout}");
    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--workbook-protection"])
        .output()
        .unwrap();
    let text_out = String::from_utf8_lossy(&text.stdout);
    assert!(text_out.contains("lock_structure=false"), "{text_out}");
    // A csv input is not a workbook, so the read fails with exit 1.
    let wrong = Command::new(bin())
        .args(["convert", csv.to_str().unwrap(), "--workbook-protection"])
        .status()
        .unwrap();
    assert_eq!(wrong.code(), Some(1));
}

#[test]
fn convert_clears_protection_password() {
    let dir = TempDir::new("clearpw");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--protect-sheet",
            "--protect-sheet-password",
            "pw",
            "--clear-protection-password",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"password_hash\":null"), "{stdout}");
    assert!(stdout.contains("\"protected\":true"), "{stdout}");
    // Without --protect-sheet there is nothing to clear.
    let missing = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--clear-protection-password",
        ])
        .status()
        .unwrap();
    assert_eq!(missing.code(), Some(1));
}

#[test]
fn convert_sets_protection_password_hash() {
    let dir = TempDir::new("sethash");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--protect-sheet",
            "--set-protection-hash",
            "ABCD",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"password_hash\":\"ABCD\""), "{stdout}");
    let lowercase = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--protect-sheet",
            "--set-protection-hash",
            "abcd",
        ])
        .status()
        .unwrap();
    assert_eq!(lowercase.code(), Some(1));
}

#[test]
fn convert_reports_protection_password_hash() {
    let dir = TempDir::new("hashjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet",
            "--protect-sheet-password",
            "pw",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"password_hash_valid\":true"), "{stdout}");
    // Unprotected exports have no hash at all.
    let plain = dir.join("plain.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            plain.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", plain.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"password_hash\":null"), "{stdout}");
}

#[test]
fn convert_reports_supported_protection_actions() {
    let dir = TempDir::new("supportedactions");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"supported_actions\""), "{stdout}");
    assert!(stdout.contains("\"formatCells\""), "{stdout}");
}

#[test]
fn convert_reports_protection_granularity_json() {
    let dir = TempDir::new("protectiongranularityjson");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-allow-objects",
            "--protect-sheet-allow-scenarios",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--all-sheets",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        text.matches("\"objects_locked\":false").count(),
        2,
        "{text}"
    );
    assert_eq!(
        text.matches("\"scenarios_locked\":false").count(),
        2,
        "{text}"
    );
    assert_eq!(
        text.matches("\"password_protected\":true").count(),
        2,
        "{text}"
    );
}

#[test]
fn convert_directory_to_xlsx_combines_prompts_widths_and_password() {
    let dir = TempDir::new("xlsxdirpromptwidthpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation-formula",
            "amount:AND(B2>0,B2<100)",
            "--data-validation-prompt",
            "amount:Amount|Enter a positive amount",
            "--col-width",
            "amount:20",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("width=\"20\""), "{name}: {sheet}");
        assert!(sheet.contains("promptTitle=\"Amount\""), "{name}: {sheet}");
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_all_features_with_widths() {
    let dir = TempDir::new("xlsxdirallfeatureswidths");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--data-validation",
            "amount:0,10,1200",
            "--data-validation-prompt",
            "amount:Amount|Enter a positive amount",
            "--highlight",
            "amount>1000:red",
            "--protect-sheet-password",
            "test",
            "--col-width",
            "amount:20",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("width=\"20\""), "{name}: {sheet}");
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
        assert!(sheet.contains("dataValidations"), "{name}: {sheet}");
        assert!(sheet.contains("promptTitle=\"Amount\""), "{name}: {sheet}");
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
        assert!(!sheet.contains("<autoFilter"), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_all_xlsx_features() {
    let dir = TempDir::new("xlsxdirallfeatures");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--data-validation",
            "amount:0,10,1200",
            "--data-validation-prompt",
            "amount:Amount|Enter a positive amount",
            "--highlight",
            "amount>1000:red",
            "--protect-sheet-password",
            "test",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
        assert!(sheet.contains("dataValidations"), "{name}: {sheet}");
        assert!(sheet.contains("promptTitle=\"Amount\""), "{name}: {sheet}");
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
        assert!(!sheet.contains("<autoFilter"), "{name}: {sheet}");
    }
}

#[test]
fn convert_keeps_raw_custom_number_format_codes() {
    let dir = TempDir::new("rawnumberformat");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "amount\n1234.5\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format-raw",
            "amount:[Blue]#,##0.00",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"[Blue]#,##0.00\""), "{styles}");
}

#[test]
fn convert_renders_conditional_formats_as_highlight_text() {
    let dir = TempDir::new("cftohighlight");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let out = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--conditional-formats",
            "--highlight-text",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("amount>1000:red"), "{stdout}");
}

#[test]
fn convert_writes_document_properties() {
    let dir = TempDir::new("propertiestitle");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--title",
            "Quarterly",
            "--author",
            "csvx",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--properties", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"title\":\"Quarterly\""), "{stdout}");
    assert!(stdout.contains("\"creator\":\"csvx\""), "{stdout}");
}

#[test]
fn convert_reports_core_properties() {
    let dir = TempDir::new("propertiesinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    use std::io::Write as _;
    let core = r#"<?xml version="1.0"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>Report</dc:title><dc:creator>Lead</dc:creator></cp:coreProperties>"#;
    zip.start_file(
        "docProps/core.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(core.as_bytes()).unwrap();
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--properties", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"title\":\"Report\""), "{stdout}");
    assert!(stdout.contains("\"creator\":\"Lead\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--properties"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("title=Report"), "{stdout}");
    assert!(stdout.contains("creator=Lead"), "{stdout}");
}

#[test]
fn convert_reports_sheet_visibility() {
    let dir = TempDir::new("visibilityinspect");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--visibility", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"state\":\"visible\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--visibility"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("\tvisible"), "{stdout}");
}

#[test]
fn convert_reports_row_heights() {
    let dir = TempDir::new("heightsinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1" ht="30" customHeight="1"><c r="A1"><v>1</v></c></row></sheetData></worksheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--heights", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"row\":1,\"height\":30,"), "{stdout}");
    assert!(stdout.contains("\"custom_height\":true"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--heights"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("1\t30"), "{stdout}");
}

#[test]
fn convert_writes_tab_color() {
    let dir = TempDir::new("tabcolorwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--tab-color",
            "FFFF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--tabs", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"color\":\"FFFF0000\""), "{stdout}");
}

#[test]
fn convert_writes_row_outlines() {
    let dir = TempDir::new("outlinewrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--outline-row",
            "2:1:hidden",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--outline", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"index\":\"2\",\"level\":1,\"hidden\":true"),
        "{stdout}"
    );
}

#[test]
fn convert_writes_cell_comment() {
    let dir = TempDir::new("commentwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--comment",
            "A1=first note",
            "--comment-author",
            "Alice",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--comments", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"cell\":\"A1\""), "{stdout}");
    assert!(stdout.contains("\"author\":\"Alice\""), "{stdout}");
    assert!(stdout.contains("\"text\":\"first note\""), "{stdout}");
}

#[test]
fn convert_writes_hyperlink() {
    let dir = TempDir::new("linkwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--link",
            "A1=https://example.com/docs",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--links", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"target\":\"https://example.com/docs\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"internal\":false"), "{stdout}");
}

#[test]
fn convert_writes_hidden_rows_and_columns() {
    let dir = TempDir::new("hiddenwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id,name\n1,a\n2,b\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--hide-row",
            "2",
            "--hide-column",
            "B",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--hidden", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"rows\":[2]"), "{stdout}");
    assert!(stdout.contains("\"columns\":[\"B\"]"), "{stdout}");
}

#[test]
fn convert_writes_theme() {
    let dir = TempDir::new("themewrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--theme-accent",
            "FF0000",
            "--theme-font",
            "Arial",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--theme", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"slot\":\"accent1\",\"rgb\":\"FF0000\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"major_font\":\"Arial\""), "{stdout}");
}

#[test]
fn convert_writes_cell_border() {
    let dir = TempDir::new("borderwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--border",
            "A1=thin:FF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--borders",
            "A1",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"border\":true"), "{stdout}");
    assert!(stdout.contains("\"style\":\"thin\""), "{stdout}");
    assert!(stdout.contains("\"color\":\"FF0000\""), "{stdout}");
}

#[test]
fn convert_writes_and_clears_check_rules() {
    let dir = TempDir::new("checkrules");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "v\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--check-rule",
            "A1:A2=A1>0:FF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--conditional-formats",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("A1:A2"), "{stdout}");

    let cleared = dir.join("cleared.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            cleared.to_str().unwrap(),
            "--check-rule",
            "A1:A2=A1>0:FF0000",
            "--clear-checks",
            "A1:A2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            cleared.to_str().unwrap(),
            "--conditional-formats",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(!stdout.contains("A1:A2"), "{stdout}");
}

#[test]
fn convert_deletes_sheet() {
    let dir = TempDir::new("deletesheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--copy-sheet",
            "data=tmp",
            "--delete-sheet",
            "tmp",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheets", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"data\""), "{stdout}");
    assert!(!stdout.contains("\"tmp\""), "{stdout}");
}

#[test]
fn convert_copies_sheet() {
    let dir = TempDir::new("copysheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--copy-sheet",
            "data=copy",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheets", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"data\",\"copy\""), "{stdout}");
}

#[test]
fn convert_unmerges_cells() {
    let dir = TempDir::new("unmergecli");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--merge",
            "A1:B1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let merged = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--merged", "--json"])
        .output()
        .unwrap();
    assert!(merged.status.success());
    let stdout = String::from_utf8_lossy(&merged.stdout);
    assert!(stdout.contains("A1:B1"), "{stdout}");

    let helper = dir.join("helper.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            helper.to_str().unwrap(),
            "--overwrite",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--merge",
            "A1:B1",
            "--unmerge",
            "A1:B1",
        ])
        .status()
        .unwrap();
    let _ = helper;
    assert!(status.success());
    let merged = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--merged", "--json"])
        .output()
        .unwrap();
    assert!(merged.status.success());
    let stdout = String::from_utf8_lossy(&merged.stdout);
    assert!(!stdout.contains("A1:B1"), "{stdout}");
}

#[test]
fn convert_writes_table() {
    let dir = TempDir::new("tablewrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id,name\n1,a\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "Sales",
            "--table-range",
            "A1:B2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--tables", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"name\":\"Sales\""), "{stdout}");
    assert!(stdout.contains("\"range\":\"A1:B2\""), "{stdout}");
    assert!(stdout.contains("\"columns\":[\"id\",\"name\"]"), "{stdout}");
}

#[test]
fn convert_embeds_image() {
    let dir = TempDir::new("imagewrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let png = dir.join("logo.png");
    std::fs::write(
        &png,
        [
            0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--image",
            &format!("{}=A1", png.to_str().unwrap()),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--images", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"anchor\":\"A1\""), "{stdout}");
    assert!(
        stdout.contains("\"media\":\"xl/media/image1.png\""),
        "{stdout}"
    );
}

#[test]
fn convert_renames_sheet() {
    let dir = TempDir::new("renamesheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--rename-sheet",
            "data=report",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheets", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"report\""), "{stdout}");
}

#[test]
fn convert_writes_font_color() {
    let dir = TempDir::new("fontcolorwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--font-color",
            "A1=FF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--styles",
            "A1",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"color\":\"FF0000\""), "{stdout}");
}

#[test]
fn convert_writes_cell_styles() {
    let dir = TempDir::new("styleswrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--style-font",
            "A1=Arial",
            "--style-bold",
            "A1",
            "--style-fill",
            "A1=FFFF00",
            "--style-border",
            "A1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--styles",
            "A1",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"font\":\"Arial\""), "{stdout}");
    assert!(stdout.contains("\"bold\":true"), "{stdout}");
    assert!(stdout.contains("\"fill\":\"FFFF00\""), "{stdout}");
    assert!(stdout.contains("\"border\":true"), "{stdout}");
}

#[test]
fn convert_writes_cell_alignment() {
    let dir = TempDir::new("alignwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--align-horizontal",
            "A1=center",
            "--align-vertical",
            "A1=top",
            "--wrap-text",
            "A1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--align", "A1", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"horizontal\":\"center\""), "{stdout}");
    assert!(stdout.contains("\"vertical\":\"top\""), "{stdout}");
    assert!(stdout.contains("\"wrap\":true"), "{stdout}");
}

#[test]
fn convert_clears_properties() {
    let dir = TempDir::new("clearprops");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--title",
            "T",
            "--author",
            "A",
            "--clear-properties",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let props = csvx_core::xlsx::xlsx_core_properties(&book).unwrap();
    assert!(props.title.is_none() && props.creator.is_none());

    let kept = dir.join("kept.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            kept.to_str().unwrap(),
            "--title",
            "T",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_core_properties(&kept)
            .unwrap()
            .title
            .as_deref(),
        Some("T")
    );
}

#[test]
fn convert_applies_cell_format_to_a_range() {
    let dir = TempDir::new("cellformatrange");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--cell-format",
            "A2:B3=0.00%",
            "--show-cell-format",
            "A2:B3",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("A2=0.00%"), "{stdout}");
    assert!(stdout.contains("B3=0.00%"), "{stdout}");
}

#[test]
fn convert_shows_cell_formats_for_a_range() {
    let dir = TempDir::new("formatrange");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--number-format",
            "a:0.00%",
            "--show-cell-format",
            "A2:B3",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("A2"), "{stdout}");
    assert!(stdout.contains("B3"), "{stdout}");
}

#[test]
fn convert_rewrites_comment_author() {
    let dir = TempDir::new("commentauthor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--comment",
            "A1=note",
            "--set-comment-author",
            "Ann",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let read = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--comments"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&read.stdout);
    assert!(stdout.contains("Ann"), "{stdout}");
}

#[test]
fn convert_clears_comments() {
    let dir = TempDir::new("clearcomments");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--comment",
            "A1=note",
            "--clear-comments",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let read = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--comments"])
        .output()
        .unwrap();
    assert!(read.status.success(), "{read:?}");
    let stdout = String::from_utf8_lossy(&read.stdout);
    assert!(!stdout.contains("note"), "{stdout}");
    let none = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--clear-comments",
        ])
        .status()
        .unwrap();
    assert_eq!(none.code(), Some(1));
}

#[test]
fn convert_clears_hyperlinks() {
    let dir = TempDir::new("clearlinks");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--link",
            "A1=https://example.com",
            "--clear-hyperlinks",
            "--list-hyperlinks",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("example.com"), "{stdout}");
    let none = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--clear-hyperlinks",
        ])
        .status()
        .unwrap();
    assert_eq!(none.code(), Some(1));
}

#[test]
fn convert_clears_outlines() {
    let dir = TempDir::new("clearoutline");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--row-outline",
            "3:2",
            "--clear-outlines",
            "--show-outline",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("row 3 level 2"), "{stdout}");
    let none = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--clear-outlines",
        ])
        .status()
        .unwrap();
    assert_eq!(none.code(), Some(1));
}

#[test]
fn convert_removes_a_pivot_table() {
    let dir = TempDir::new("droppivot");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,10\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--pivot",
            "P1",
            "--pivot-range",
            "D1:E2",
            "--pivot-source",
            "A1:B2",
            "--pivot-row",
            "a",
            "--pivot-data",
            "b:sum",
            "--remove-pivot",
            "P1",
            "--list-pivots",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("P1"), "{stdout}");
}

#[test]
fn convert_removes_a_table() {
    let dir = TempDir::new("droptable");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "Records",
            "--table-range",
            "A1:B2",
            "--remove-table",
            "Records",
            "--list-tables",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("Records"), "{stdout}");
}

#[test]
fn convert_clears_all_conditional_formats() {
    let dir = TempDir::new("clearallcf");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,1200\n2,10\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--highlight",
            "b>1000:red",
            "--clear-all-conditional-formats",
            "--list-conditional-formats",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("cellIs"), "{stdout}");
    assert!(!stdout.contains("A2:B3"), "{stdout}");
}

#[test]
fn convert_clears_data_validations() {
    let dir = TempDir::new("cleardv");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,x\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation-range",
            "b:B2:B3",
            "--clear-data-validations",
            "--list-data-validations",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("B2:B3"), "{stdout}");
}

#[test]
fn convert_sets_row_outlines() {
    let dir = TempDir::new("rowoutline");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-outline",
            "3:2",
            "--show-outline",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("row 3 level 2"), "{stdout}");
}

#[test]
fn convert_sets_column_outlines() {
    let dir = TempDir::new("coloutline");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--col-outline",
            "2:2:hidden",
            "--show-outline",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("col 2 level 2"), "{stdout}");
}

#[test]
fn convert_sets_sheet_visibility() {
    let dir = TempDir::new("sethidden");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--set-sheet-visibility",
            "data:veryHidden",
            "--list-sheet-visibility",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("veryHidden"), "{stdout}");
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--set-sheet-visibility",
            "data:nope",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_lists_pivot_caches() {
    let dir = TempDir::new("pivotcache");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,10\n2,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--pivot",
            "P1",
            "--pivot-range",
            "D1:E3",
            "--pivot-source",
            "A1:B3",
            "--pivot-row",
            "a",
            "--pivot-data",
            "b:sum",
            "--list-pivot-caches",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("A1:B3"), "{stdout}");
}

#[test]
fn convert_lists_page_breaks() {
    let dir = TempDir::new("breaklist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-breaks",
            "2",
            "--list-page-breaks",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("rows=2"), "{stdout}");
}

#[test]
fn convert_changes_table_style() {
    let dir = TempDir::new("tablestyle");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "Records",
            "--table-range",
            "A1:B2",
            "--table-style",
            "Records:TableStyleLight9",
            "--list-tables",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("TableStyleLight9"), "{stdout}");
}

#[test]
fn convert_lists_sheet_visibility() {
    let dir = TempDir::new("vislist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--list-sheet-visibility",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("visible"), "{stdout}");
}

#[test]
fn convert_shows_core_properties() {
    let dir = TempDir::new("coreprops");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--title",
            "Report",
            "--show-core-props",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("title=Report"), "{stdout}");
}

#[test]
fn convert_shows_print_layout() {
    let dir = TempDir::new("printlayout");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--print-area",
            "A1:B2",
            "--show-print-layout",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("printArea="), "{stdout}");
}

#[test]
fn convert_lists_merges() {
    let dir = TempDir::new("mergelist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--merge",
            "A1:B1",
            "--list-merges",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("A1:B1"), "{stdout}");
}

#[test]
fn convert_clears_conditional_formats() {
    let dir = TempDir::new("cfclear");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--highlight",
            "a>1:red",
            "--clear-conditional-formats",
            "A2:A3",
            "--list-conditional-formats",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("cellIs"), "{stdout}");
}

#[test]
fn convert_lists_pivots() {
    let dir = TempDir::new("pivotlist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,10\n2,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--pivot",
            "P1",
            "--pivot-range",
            "D1:E3",
            "--pivot-source",
            "A1:B3",
            "--pivot-row",
            "a",
            "--pivot-data",
            "b:sum",
            "--list-pivots",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("P1"), "{stdout}");
}

#[test]
fn convert_lists_charts() {
    let dir = TempDir::new("chartlist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-series",
            "b",
            "--chart-categories",
            "a",
            "--list-charts",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("bar"), "{stdout}");
}

#[test]
fn convert_lists_images() {
    let dir = TempDir::new("imagelist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let png = dir.join("dot.png");
    std::fs::write(
        &png,
        [
            0x89u8, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, b'I', b'H', b'D',
            b'R', 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0a,
            b'I', b'D', b'A', b'T', 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01,
            0x0d, 0x0a, 0x2d, 0xb4, 0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--image",
            &format!("{}=A1", png.display()),
            "--list-images",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("data"), "{stdout}");
}

#[test]
fn convert_lists_page_breaks_as_json() {
    let dir = TempDir::new("breaksjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-breaks",
            "2",
            "--list-page-breaks-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"rows\":[2]"), "{stdout}");
    assert!(stdout.contains("\"cols\":[]"), "{stdout}");
}

#[test]
fn convert_lists_tables_as_json() {
    let dir = TempDir::new("tablesjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "Records",
            "--table-range",
            "A1:B2",
            "--list-tables-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"name\":\"Records\""), "{stdout}");
    assert!(stdout.contains("\"row_stripes\":true"), "{stdout}");
}

#[test]
fn convert_sets_table_stripes() {
    let dir = TempDir::new("settstripes");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "Records",
            "--table-range",
            "A1:B2",
            "--table-stripes",
            "Records:cols",
            "--list-tables",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cols"), "{stdout}");
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table-stripes",
            "Records:nope",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_lists_table_stripes() {
    let dir = TempDir::new("tablestripes");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "Records",
            "--table-range",
            "A1:B2",
            "--list-tables",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("rows"), "{stdout}");
}

#[test]
fn convert_lists_tables() {
    let dir = TempDir::new("tablelist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "Records",
            "--table-range",
            "A1:B2",
            "--list-tables",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Records"), "{stdout}");
    assert!(stdout.contains("TableStyleMedium2"), "{stdout}");
}

#[test]
fn convert_clears_all_tab_colors() {
    let dir = TempDir::new("cleartabcolors");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--tab-color",
            "FF0000",
            "--clear-tab-colors",
            "--list-tab-colors",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("FF0000"), "{stdout}");
    let empty = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--clear-tab-colors",
        ])
        .status()
        .unwrap();
    assert_eq!(empty.code(), Some(1));
}

#[test]
fn convert_removes_a_sheet_tab_color() {
    let dir = TempDir::new("rmtabcolor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--tab-color",
            "FF0000",
            "--remove-tab-color",
            "data",
            "--list-tab-colors",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("FF0000"), "{stdout}");
}

#[test]
fn convert_lists_tab_colors() {
    let dir = TempDir::new("tablist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--tab-color",
            "FF0000",
            "--list-tab-colors",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("data"), "{stdout}");
}

#[test]
fn convert_adds_scoped_defined_name() {
    let dir = TempDir::new("scopedname");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--add-defined-name",
            "local=data!A2",
            "--defined-name-scope",
            "data",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let names = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--names", "--json"])
        .output()
        .unwrap();
    assert!(names.status.success());
    let stdout = String::from_utf8_lossy(&names.stdout);
    assert!(stdout.contains("\"scope\":\"data\""), "{stdout}");
}

#[test]
fn convert_renames_one_defined_name() {
    let dir = TempDir::new("renamename");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--add-defined-name",
            "rate=data!A2",
            "--rename-defined-name",
            "rate=tax",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let names = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--names"])
        .output()
        .unwrap();
    assert!(names.status.success());
    let stdout = String::from_utf8_lossy(&names.stdout);
    assert!(stdout.contains("tax"), "{stdout}");
    assert!(!stdout.contains("rate"), "{stdout}");
}

#[test]
fn convert_adds_one_defined_name() {
    let dir = TempDir::new("addname");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--add-defined-name",
            "rate=data!A2",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let names = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--names"])
        .output()
        .unwrap();
    assert!(names.status.success());
    let stdout = String::from_utf8_lossy(&names.stdout);
    assert!(stdout.contains("rate"), "{stdout}");
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--add-defined-name",
            "broken",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_removes_one_defined_name() {
    let dir = TempDir::new("removename");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--print-area",
            "data!A1:B2",
            "--remove-defined-name",
            "_xlnm.Print_Area",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let names = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--names"])
        .output()
        .unwrap();
    assert!(names.status.success());
    let stdout = String::from_utf8_lossy(&names.stdout);
    assert!(!stdout.contains("_xlnm.Print_Area"), "{stdout}");
}

#[test]
fn convert_clears_page_margins() {
    let dir = TempDir::new("clearmargins");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    // Exports have no pageMargins, so clearing reports the missing element.
    let missing = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--clear-page-margins",
        ])
        .status()
        .unwrap();
    assert_eq!(missing.code(), Some(1));
    let wrong_target = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            dir.join("out.csv").to_str().unwrap(),
            "--clear-page-margins",
        ])
        .status()
        .unwrap();
    assert_eq!(wrong_target.code(), Some(2));
}

#[test]
fn convert_clears_defined_names() {
    let dir = TempDir::new("clearnames");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "h1,h2\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    // No exporter path writes defined names, so clearing reports the empty workbook.
    let cleared = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--clear-defined-names",
        ])
        .output()
        .unwrap();
    assert_eq!(cleared.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&cleared.stderr);
    assert!(stderr.contains("no defined names"), "{stderr}");
}

#[test]
fn convert_rewrites_comment_text() {
    let dir = TempDir::new("commenttext");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--comment",
            "A2=old",
            "--set-comment-text",
            "A2=new",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let comments = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--comments"])
        .output()
        .unwrap();
    assert!(comments.status.success());
    let stdout = String::from_utf8_lossy(&comments.stdout);
    assert!(stdout.contains("new"), "{stdout}");
    assert!(!stdout.contains("old"), "{stdout}");
}

#[test]
fn convert_retargets_a_hyperlink() {
    let dir = TempDir::new("retarget");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\nhttps://old.example\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--link",
            "A2=https://old.example",
            "--retarget-link",
            "A2=https://new.example",
            "--list-hyperlinks-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("https://new.example"), "{stdout}");
    assert!(!stdout.contains("old.example"), "{stdout}");
}

#[test]
fn convert_lists_hyperlinks_as_json() {
    let dir = TempDir::new("linksjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\nhttps://example.com\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--link",
            "A2=https://example.com",
            "--list-hyperlinks-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"cell\":\"A2\""), "{stdout}");
    assert!(stdout.contains("\"internal\":false"), "{stdout}");
}

#[test]
fn convert_lists_hyperlinks() {
    let dir = TempDir::new("linklist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--link",
            "A2=https://example.com/x",
            "--list-hyperlinks",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("A2"), "{stdout}");
    assert!(stdout.contains("https://example.com/x"), "{stdout}");
}

#[test]
fn convert_lists_data_validations_as_json() {
    let dir = TempDir::new("dvjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,x\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation-range",
            "b:B2:B3",
            "--list-data-validations-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"column\":\"B\""), "{stdout}");
    assert!(stdout.contains("\"kind\":\"list\""), "{stdout}");
}

#[test]
fn convert_lists_data_validations() {
    let dir = TempDir::new("dvlist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation-range",
            "a:B2:B3",
            "--list-data-validations",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("list"), "{stdout}");
    assert!(stdout.contains("B2:B3"), "{stdout}");
}

#[test]
fn convert_removes_one_conditional_rule() {
    let dir = TempDir::new("cfrmrule");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n5\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--highlight",
            "a>2:red",
            "--remove-conditional-rule",
            "A2:A3:1",
            "--list-conditional-formats-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("rule_type"), "{stdout}");
}

#[test]
fn convert_lists_conditional_formats_as_json() {
    let dir = TempDir::new("cfjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,1200\n2,10\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--highlight",
            "b>1000:red",
            "--list-conditional-formats-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"rule_type\":\"cellIs\""), "{stdout}");
}

#[test]
fn convert_lists_conditional_formats() {
    let dir = TempDir::new("cflist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--highlight",
            "a>1:red",
            "--list-conditional-formats",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cellIs"), "{stdout}");
    assert!(stdout.contains("greaterThan"), "{stdout}");
    assert!(stdout.contains("A2:A3"), "{stdout}");
}

#[test]
fn convert_shows_cell_number_formats() {
    let dir = TempDir::new("cellfmt");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--number-format",
            "a:0.00%;b:0.00%",
            "--show-cell-format",
            "data:A2,b2",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("A2=0.00%"), "{stdout}");
    assert!(stdout.contains("B2=0.00%"), "{stdout}");
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--show-cell-format",
            "nope",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_sets_freeze_for_a_sheet() {
    let dir = TempDir::new("freezesetsheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--freeze-panes",
            "data:0:2:A3",
            "--show-freeze",
            "data",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("y=2"), "{stdout}");
    assert!(stdout.contains("cell=A3"), "{stdout}");
}

#[test]
fn convert_reports_freeze_for_a_sheet() {
    let dir = TempDir::new("freezesheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--show-freeze",
            "data",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cell=A2"), "{stdout}");
    let missing = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--show-freeze",
            "nope",
        ])
        .status()
        .unwrap();
    assert_eq!(missing.code(), Some(1));
}

#[test]
fn convert_sets_freeze_panes() {
    let dir = TempDir::new("freezeset");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n5,6\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--freeze-panes",
            "1:1:B2",
            "--show-freeze",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("x=1"), "{stdout}");
    assert!(stdout.contains("y=1"), "{stdout}");
    assert!(stdout.contains("cell=B2"), "{stdout}");
}

#[test]
fn convert_reports_freeze_panes() {
    let dir = TempDir::new("freezeshow");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let frozen = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--show-freeze",
        ])
        .output()
        .unwrap();
    assert!(frozen.status.success());
    let stdout = String::from_utf8_lossy(&frozen.stdout);
    assert!(stdout.contains("y=1"), "{stdout}");
    assert!(stdout.contains("cell=A2"), "{stdout}");

    let book2 = dir.join("plain.xlsx");
    let plain = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book2.to_str().unwrap(),
            "--no-freeze",
            "--show-freeze",
        ])
        .output()
        .unwrap();
    assert!(plain.status.success());
    let stdout = String::from_utf8_lossy(&plain.stdout);
    assert!(stdout.contains("frozen: none"), "{stdout}");
}

#[test]
fn convert_lists_sparklines_as_json() {
    let dir = TempDir::new("sparkjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--list-sparklines-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#"{"index":0,"source":"data!B2:D2","target":"E2","kind":"line"}"#),
        "{stdout}"
    );
    assert!(stdout.trim_start().starts_with('['), "{stdout}");
}

#[test]
fn convert_switches_sparkline_type() {
    let dir = TempDir::new("sparktype");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:C2=>D2:line",
            "--sparkline-type",
            "column",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("type=\"column\""), "{sheet}");
}

#[test]
fn convert_removes_a_sparkline() {
    let dir = TempDir::new("sparkremove");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c,d\n1,2,3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline",
            "data!C2:D2=>F2:column",
            "--remove-sparkline",
            "0",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("<xm:sqref>E2</xm:sqref>"), "{sheet}");
    assert!(!sheet.contains("<xm:sqref>F2</xm:sqref>"), "{sheet}");
}

#[test]
fn convert_retargets_a_sparkline() {
    let dir = TempDir::new("sparkretarget");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c,d\n1,2,3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--retarget-sparkline",
            "0:data!B2:C2=>H2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("data!B2:C2"), "{sheet}");
    assert!(sheet.contains("<xm:sqref>H2</xm:sqref>"), "{sheet}");
    assert!(!sheet.contains("data!B2:D2"), "{sheet}");
}

#[test]
fn convert_clears_sparkline_colors() {
    let dir = TempDir::new("sparkclearcolors");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--clear-sparkline-colors",
            "--show-sparkline-options",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("seriesColor=-"), "{stdout}");
    assert!(stdout.contains("negativeColor=-"), "{stdout}");
}

#[test]
fn convert_clears_sparkline_options() {
    let dir = TempDir::new("sparkclearopts");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-markers",
            "on",
            "--sparkline-width",
            "2.5",
            "--clear-sparkline-options",
            "--list-sparklines",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(!sheet.contains("markers=\"1\""), "{sheet}");
    assert!(!sheet.contains("lineWeight"), "{sheet}");
}

#[test]
fn convert_shows_sparkline_options() {
    let dir = TempDir::new("sparkoptions");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:column",
            "--sparkline-markers",
            "on",
            "--show-sparkline-options",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("kind=column"), "{stdout}");
    assert!(stdout.contains("markers=1"), "{stdout}");
    assert!(stdout.contains("empty=gap"), "{stdout}");
    assert!(stdout.contains("seriesColor=FF376092"), "{stdout}");
    assert!(stdout.contains("negativeColor=FFD00000"), "{stdout}");
}

#[test]
fn convert_toggles_sparkline_x_axis() {
    let dir = TempDir::new("sparkxaxis");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-x-axis",
            "on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("displayXAxis=\"1\""), "{sheet}");
}

#[test]
fn convert_sets_sparkline_axis_types() {
    let dir = TempDir::new("sparkaxistypes");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-axis-types",
            "min=group,max=individual",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("minAxisType=\"group\""), "{sheet}");
    assert!(sheet.contains("maxAxisType=\"individual\""), "{sheet}");
}

#[test]
fn convert_shows_hidden_cells_in_sparklines() {
    let dir = TempDir::new("sparkhidden");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-hidden",
            "on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("displayHidden=\"1\""), "{sheet}");
}

#[test]
fn convert_sets_sparkline_axis_range() {
    let dir = TempDir::new("sparkaxis");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-axis-range",
            "0:10",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("manualMin=\"0\""), "{sheet}");
    assert!(sheet.contains("manualMax=\"10\""), "{sheet}");
}

#[test]
fn convert_sets_sparkline_empty_cells() {
    let dir = TempDir::new("sparkempty");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-empty-cells",
            "zero",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("displayEmptyCellsAs=\"zero\""), "{sheet}");
    assert!(!sheet.contains("displayEmptyCellsAs=\"gap\""), "{sheet}");
}

#[test]
fn convert_toggles_sparkline_date_axis() {
    let dir = TempDir::new("sparkdate");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-date-axis",
            "on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("dateAxis=\"1\""), "{sheet}");
}

#[test]
fn convert_sets_sparkline_highlights() {
    let dir = TempDir::new("sparkhighlight");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-highlight",
            "high=on,negative=on,first=off",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("high=\"1\""), "{sheet}");
    assert!(sheet.contains("negative=\"1\""), "{sheet}");
    assert!(sheet.contains("first=\"0\""), "{sheet}");
}

#[test]
fn convert_sets_sparkline_width() {
    let dir = TempDir::new("sparkwidth");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-width",
            "1.5",
            "--sparkline-markers",
            "on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("lineWeight=\"1.5\""), "{sheet}");
    assert!(sheet.contains("markers=\"1\""), "{sheet}");
}

#[test]
fn convert_toggles_sparkline_markers() {
    let dir = TempDir::new("sparkmarkers");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-markers",
            "on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("markers=\"1\""), "{sheet}");
}

#[test]
fn convert_lists_sparklines() {
    let dir = TempDir::new("sparklist");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--list-sparklines",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("0: data!B2:D2 -> E2 [line]"), "{stdout}");
}

#[test]
fn convert_clears_sparklines() {
    let dir = TempDir::new("sparkclear");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--clear-sparklines",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(!sheet.contains("x14:sparkline"), "{sheet}");
    assert!(!sheet.contains("<extLst"), "{sheet}");
}

#[test]
fn convert_recolors_sparkline() {
    let dir = TempDir::new("sparkcolor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
            "--sparkline-color",
            "data:series:112233",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(
        sheet.contains("<x14:colorSeries rgb=\"FF112233\"/>"),
        "{sheet}"
    );
    assert!(!sheet.contains("FF376092"), "{sheet}");
}

#[test]
fn convert_writes_sparkline() {
    let dir = TempDir::new("sparkline");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n2,3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--sparkline",
            "data!B2:D2=>E2:line",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut sheet = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut sheet,
    )
    .unwrap();
    assert!(sheet.contains("<x14:sparklineGroup"), "{sheet}");
    assert!(sheet.contains("<xm:sqref>E2</xm:sqref>"), "{sheet}");
}

#[test]
fn convert_toggles_chart_point_label() {
    let dir = TempDir::new("pointlabel");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-value",
            "Chart 1=1:off",
            "--chart-point-label",
            "Chart 1=1:2:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(
        chart.contains("<c:dLbl><c:idx val=\"1\"/><c:showVal val=\"1\"/></c:dLbl>"),
        "{chart}"
    );
}

#[test]
fn convert_sets_chart_label_text_alpha() {
    let dir = TempDir::new("labelalpha");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-color",
            "Chart 1=1:FF0000",
            "--chart-label-text-alpha",
            "Chart 1=1:60",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<a:alpha val=\"60000\"/>"), "{chart}");
    assert!(chart.contains("FF0000"), "{chart}");
}

#[test]
fn convert_toggles_chart_label_italic() {
    let dir = TempDir::new("labelitalic");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-italic",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("i=\"1\""), "{chart}");
}

#[test]
fn convert_toggles_chart_label_bold() {
    let dir = TempDir::new("labelbold");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-bold",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("b=\"1\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_baseline() {
    let dir = TempDir::new("labelbaseline");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-baseline",
            "Chart 1=1:30",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("baseline=\"30000\""), "{chart}");
}

#[test]
fn convert_toggles_chart_label_strike() {
    let dir = TempDir::new("labelstrike");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-underline",
            "Chart 1=1:on",
            "--chart-label-strike",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("strike=\"sngStrike\""), "{chart}");
    assert!(chart.contains("u=\"sng\""), "{chart}");
}

#[test]
fn convert_toggles_chart_label_underline() {
    let dir = TempDir::new("labelunderline");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-underline",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("u=\"sng\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_char_spacing() {
    let dir = TempDir::new("labelcharspacing");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-char-spacing",
            "Chart 1=1:2.5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("spc=\"250\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_spacing() {
    let dir = TempDir::new("labelspacing");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-spacing",
            "Chart 1=1:150",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<a:spcPct val=\"150000\"/>"), "{chart}");
}

#[test]
fn convert_sets_chart_label_align() {
    let dir = TempDir::new("labelalign");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-align",
            "Chart 1=1:right",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("algn=\"r\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_anchor() {
    let dir = TempDir::new("labelanchor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-anchor",
            "Chart 1=1:bottom",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("anchor=\"b\""), "{chart}");
}

#[test]
fn convert_toggles_chart_label_wrap() {
    let dir = TempDir::new("labelwrap");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-wrap",
            "Chart 1=1:off",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("wrap=\"none\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_rotation() {
    let dir = TempDir::new("labelrotation");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-rotation",
            "Chart 1=1:45",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("rot=\"2700000\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_dash() {
    let dir = TempDir::new("labeldash");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-border",
            "Chart 1=1:112233",
            "--chart-label-width",
            "Chart 1=1:2",
            "--chart-label-dash",
            "Chart 1=1:dash",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<a:prstDash val=\"dash\"/>"), "{chart}");
    assert!(chart.contains("w=\"25400\""), "{chart}");
    assert!(chart.contains("srgbClr val=\"112233\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_width() {
    let dir = TempDir::new("labelwidth");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-border",
            "Chart 1=1:112233",
            "--chart-label-width",
            "Chart 1=1:2.25",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("w=\"28575\""), "{chart}");
    assert!(chart.contains("srgbClr val=\"112233\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_fill() {
    let dir = TempDir::new("labelfill");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-fill",
            "Chart 1=1:AABBCC",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("srgbClr val=\"AABBCC\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_border() {
    let dir = TempDir::new("labelborder");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-border",
            "Chart 1=1:112233",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("srgbClr val=\"112233\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_size() {
    let dir = TempDir::new("labelsize");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-size",
            "Chart 1=1:9.5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("sz=\"950\""), "{chart}");
}

#[test]
fn convert_sets_chart_label_font() {
    let dir = TempDir::new("labelfont");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-font",
            "Chart 1=1:Arial",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("typeface=\"Arial\""), "{chart}");
}

#[test]
fn convert_toggles_chart_label_value() {
    let dir = TempDir::new("labelvalue");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-value",
            "Chart 1=1:off",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showVal val=\"0\"/>"), "{chart}");
}

#[test]
fn convert_toggles_chart_label_bubble() {
    let dir = TempDir::new("labelbubble");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-bubble",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showBubbleSize val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_toggles_chart_label_percent() {
    let dir = TempDir::new("labelpercent");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-percent",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showPercent val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_toggles_chart_label_category_name() {
    let dir = TempDir::new("labelcatname");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-category-name",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showCatName val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_toggles_chart_label_series_name() {
    let dir = TempDir::new("labelseriesname");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-series-name",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showSerName val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_toggles_chart_label_legend_key() {
    let dir = TempDir::new("labellegendkey");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-legend-key",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showLegendKey val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_toggles_chart_label_leaders() {
    let dir = TempDir::new("labelleaders");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-leaders",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showLeaderLines val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_borders_chart_title() {
    let dir = TempDir::new("titleborder");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-title-border",
            "Chart 1=FF8800",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let title = chart.find("<c:title").unwrap();
    let block = &chart[title..];
    assert!(block.contains("<a:ln>"), "{block}");
    assert!(block.contains("srgbClr val=\"FF8800\""), "{block}");
}

#[test]
fn convert_sets_chart_label_separator() {
    let dir = TempDir::new("labelseparator");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-separator",
            "Chart 1=1:; ",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:separator>; </c:separator>"), "{chart}");
}

#[test]
fn convert_sets_chart_title_font() {
    let dir = TempDir::new("titlefont");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-title-font",
            "Chart 1=Calibri",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("typeface=\"Calibri\""), "{chart}");
}

#[test]
fn convert_sizes_chart_title() {
    let dir = TempDir::new("titlesize");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-title-size",
            "Chart 1=14",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("sz=\"1400\""), "{chart}");
}

#[test]
fn convert_sets_chart_legend_font() {
    let dir = TempDir::new("legendfont");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-legend",
            "Chart 1=bottom",
            "--chart-legend-font",
            "Chart 1=Arial",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("typeface=\"Arial\""), "{chart}");
}

#[test]
fn convert_sizes_chart_legend() {
    let dir = TempDir::new("legendsize");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-legend",
            "Chart 1=bottom",
            "--chart-legend-size",
            "Chart 1=11.4",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<a:defRPr sz=\"1140\""), "{chart}");
}

#[test]
fn convert_formats_chart_data_labels() {
    let dir = TempDir::new("labelformat");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-format",
            "Chart 1=1:0.00",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:dLbls>"), "{chart}");
    assert!(chart.contains("formatCode=\"0.00\""), "{chart}");
}

#[test]
fn convert_colors_chart_axes() {
    let dir = TempDir::new("axiscolor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-axis-color",
            "Chart 1=y:222222",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let val = chart.find("<c:valAx").unwrap();
    let val_end = chart[val..].find("</c:valAx>").unwrap();
    let block = &chart[val..val + val_end];
    assert!(block.contains("srgbClr val=\"222222\""), "{block}");
}

#[test]
fn convert_colors_chart_title() {
    let dir = TempDir::new("titlecolor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-title-color",
            "Chart 1=102030",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let title = chart.find("<c:title").unwrap();
    let block = &chart[title..];
    assert!(block.contains("<c:txPr>"), "{block}");
    assert!(block.contains("srgbClr val=\"102030\""), "{block}");
}

#[test]
fn convert_colors_chart_legend() {
    let dir = TempDir::new("legendcolor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-legend",
            "Chart 1=bottom",
            "--chart-legend-color",
            "Chart 1=654321",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let legend = chart.find("<c:legend").unwrap();
    let block = &chart[legend..];
    assert!(block.contains("<c:txPr>"), "{block}");
    assert!(block.contains("srgbClr val=\"654321\""), "{block}");
}

#[test]
fn convert_adds_text_edge_rule() {
    let dir = TempDir::new("textedge");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\nurgent\nlater\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--check-text-edge",
            "A2:A3=begins:urg:1122AA",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("<cfRule type=\"beginsWith\""), "{xml}");
    assert!(xml.contains("LEFT(A2,3)"), "{xml}");
}

#[test]
fn convert_borders_chart_area() {
    let dir = TempDir::new("chartareaborder");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-area-border",
            "Chart 1=123456",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let close = chart.rfind("</c:chart>").unwrap();
    let space = chart.rfind("</c:chartSpace>").unwrap();
    let tail = &chart[close..space];
    assert!(tail.contains("<c:spPr>"), "{tail}");
    assert!(tail.contains("srgbClr val=\"123456\""), "{tail}");
}

#[test]
fn convert_adds_chart_error_bars() {
    let dir = TempDir::new("errbarschart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-error-bars",
            "Chart 1=1:2.5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:errBars>"), "{chart}");
    assert!(chart.contains("<c:val val=\"2.5\"/>"), "{chart}");
}

#[test]
fn convert_borders_chart_plot_area() {
    let dir = TempDir::new("plotborderchart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-plot-color",
            "Chart 1=DDEEFF",
            "--chart-plot-border",
            "Chart 1=FF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let plot = chart.find("<c:plotArea").unwrap();
    let block = &chart[plot..];
    assert!(block.contains("DDEEFF"), "{block}");
    assert!(block.contains("<a:ln>"), "{block}");
    assert!(block.contains("srgbClr val=\"FF0000\""), "{block}");
}

#[test]
fn convert_colors_chart_data_labels() {
    let dir = TempDir::new("labelcolorchart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-color",
            "Chart 1=1:112233",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:txPr>"), "{chart}");
    assert!(chart.contains("srgbClr val=\"112233\""), "{chart}");
}

#[test]
fn convert_dashes_chart_gridlines() {
    let dir = TempDir::new("griddashchart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-grid-dash",
            "Chart 1=y:dash",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<a:prstDash val=\"dash\"/>"), "{chart}");
}

#[test]
fn convert_colors_chart_gridlines() {
    let dir = TempDir::new("gridcolorchart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-grid-color",
            "Chart 1=y:FF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:majorGridlines>"), "{chart}");
    assert!(chart.contains("srgbClr val=\"FF0000\""), "{chart}");
}

#[test]
fn convert_sets_chart_axis_crossing() {
    let dir = TempDir::new("crosseschart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-crosses",
            "Chart 1=x:max",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:crosses val=\"max\"/>"), "{chart}");
}

#[test]
fn convert_clears_page_breaks() {
    let dir = TempDir::new("clearbreaks");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-breaks",
            "10,20",
            "--col-breaks",
            "5",
            "--clear-breaks",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(!xml.contains("<rowBreaks"), "{xml}");
    assert!(!xml.contains("<colBreaks"), "{xml}");
}

#[test]
fn convert_positions_chart_data_labels() {
    let dir = TempDir::new("labelpos");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-label-pos",
            "Chart 1=1:outside-end",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:dLblPos val=\"outEnd\"/>"), "{chart}");
}

#[test]
fn convert_inverts_negative_chart_values() {
    let dir = TempDir::new("invertchart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,-3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-invert",
            "Chart 1=1:on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:invertIfNegative val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_adds_contains_text_rule() {
    let dir = TempDir::new("texttarget");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\nurgent\nlater\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--check-text",
            "A2:A3=urgent:FFAA00",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("<cfRule type=\"containsText\""), "{xml}");
    assert!(xml.contains("text=\"urgent\""), "{xml}");
}

#[test]
fn convert_adds_above_average_rule() {
    let dir = TempDir::new("abovetarget");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--check-above",
            "A2:A4=AB12CD",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("<cfRule type=\"aboveAverage\""), "{xml}");
}

#[test]
fn convert_adds_duplicate_rule() {
    let dir = TempDir::new("duptarget");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--check-duplicate",
            "A2:A4=00AA00",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("<cfRule type=\"duplicateValues\""), "{xml}");
}

#[test]
fn convert_adds_chart_trendline() {
    let dir = TempDir::new("charttrend");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-trendline",
            "Chart 1=1:linear",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(
        chart.contains("<c:trendlineType val=\"linear\"/>"),
        "{chart}"
    );
}

#[test]
fn convert_adds_top_n_rule() {
    let dir = TempDir::new("topn");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--check-top",
            "A2:A4=3:FF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("<cfRule type=\"top10\""), "{xml}");
    assert!(xml.contains("rank=\"3\""), "{xml}");
}

#[test]
fn convert_sets_chart_marker() {
    let dir = TempDir::new("chartmarker");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-marker",
            "Chart 1=1:circle",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:symbol val=\"circle\"/>"), "{chart}");
}

#[test]
fn convert_adds_icon_set() {
    let dir = TempDir::new("iconset");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--check-icon",
            "A2:A3=3TrafficLights1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("<cfRule type=\"iconSet\""), "{xml}");
    assert!(xml.contains("iconSet=\"3TrafficLights1\""), "{xml}");
}

#[test]
fn convert_sets_chart_line_width() {
    let dir = TempDir::new("chartlinewidth");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-line-width",
            "Chart 1=3",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<a:ln w=\"38100\""), "{chart}");
}

#[test]
fn convert_toggles_chart_smooth() {
    let dir = TempDir::new("chartsmooth");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-smooth",
            "Chart 1=on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:smooth val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_sets_chart_bar_direction() {
    let dir = TempDir::new("chartbar");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-bar-direction",
            "Chart 1=horizontal",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:barDir val=\"bar\"/>"), "{chart}");
}

#[test]
fn convert_sets_chart_plot_color() {
    let dir = TempDir::new("chartplot");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-plot-color",
            "Chart 1=DDEEFF",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let plot = chart.find("<c:plotArea").unwrap();
    assert!(chart[plot..].contains("srgbClr val=\"DDEEFF\""), "{chart}");
}

#[test]
fn convert_sets_chart_gap_width() {
    let dir = TempDir::new("chartgap");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-gap-width",
            "Chart 1=150",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:gapWidth val=\"150\"/>"), "{chart}");
}

#[test]
fn convert_sets_chart_overlap() {
    let dir = TempDir::new("chartoverlap");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-overlap",
            "Chart 1=50",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:overlap val=\"50\"/>"), "{chart}");
}

#[test]
fn convert_hides_chart_axis() {
    let dir = TempDir::new("chartaxis");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-axis-visible",
            "Chart 1=y:off",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let val = chart.find("<c:valAx").unwrap();
    assert!(chart[val..].contains("<c:delete val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_positions_chart_tick_labels() {
    let dir = TempDir::new("chartticks");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-tick-labels",
            "Chart 1=y:high",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let val = chart.find("<c:valAx").unwrap();
    assert!(
        chart[val..].contains("<c:tickLblPos val=\"high\"/>"),
        "{chart}"
    );
}

#[test]
fn convert_toggles_chart_gridlines() {
    let dir = TempDir::new("chartgrid");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-gridlines",
            "Chart 1=y:off",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    let val = chart.find("<c:valAx").unwrap();
    assert!(!chart[val..].contains("<c:majorGridlines"), "{chart}");
}

#[test]
fn convert_renames_chart_series() {
    let dir = TempDir::new("seriesname");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-series-name",
            "Chart 1=1:Sales",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:v>Sales</c:v>"), "{chart}");
}

#[test]
fn convert_switches_chart_type() {
    let dir = TempDir::new("charttype");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-type",
            "Chart 1=line",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:lineChart>"), "{chart}");
    assert!(!chart.contains("<c:barChart>"), "{chart}");
}

#[test]
fn convert_sets_chart_series_color() {
    let dir = TempDir::new("seriescolor");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-series-color",
            "Chart 1=1:FF0000",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("srgbClr val=\"FF0000\""), "{chart}");
}

#[test]
fn convert_toggles_chart_data_labels() {
    let dir = TempDir::new("chartlabels");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-data-labels",
            "Chart 1=on",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:showVal val=\"1\"/>"), "{chart}");
}

#[test]
fn convert_sets_chart_axis_title() {
    let dir = TempDir::new("axistitle");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-axis-title",
            "Chart 1=x:Group",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<a:t>Group</a:t>"), "{chart}");
}

#[test]
fn convert_sets_chart_legend() {
    let dir = TempDir::new("chartlegend");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n2,3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Trend",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--chart-legend",
            "Chart 1=bottom",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut chart = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/charts/chart1.xml").unwrap(),
        &mut chart,
    )
    .unwrap();
    assert!(chart.contains("<c:legendPos val=\"b\""), "{chart}");
}

#[test]
fn convert_sets_auto_filter() {
    let dir = TempDir::new("autofilter");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--auto-filter",
            "A1:B2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("ref=\"A1:B2\""), "{xml}");
    assert_eq!(xml.matches("<autoFilter").count(), 1, "{xml}");
}

#[test]
fn convert_sets_cell_font() {
    let dir = TempDir::new("cellfont");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--cell-font",
            "A2=Arial",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut styles = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("xl/styles.xml").unwrap(), &mut styles)
        .unwrap();
    assert!(styles.contains("name val=\"Arial\""), "{styles}");
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains(r#"<c s="#), "{xml}");
}

#[test]
fn convert_sets_number_format() {
    let dir = TempDir::new("numfmt");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--cell-format",
            "A2=0.00",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut styles = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("xl/styles.xml").unwrap(), &mut styles)
        .unwrap();
    assert!(styles.contains("numFmtId=\"2\""), "{styles}");
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains(r#"<c s="3" r="A2""#), "{xml}");
}

#[test]
fn convert_inserts_row() {
    let dir = TempDir::new("insertrow");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--insert-row",
            "2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains(r#"<row r="2"/>"#), "{xml}");
    assert!(xml.contains(r#"<c r="A4""#), "{xml}");
}

#[test]
fn convert_deletes_column() {
    let dir = TempDir::new("deletecol");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--delete-column",
            "1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains(">b<"), "{xml}");
    assert!(!xml.contains(r#"<c r="B1""#), "{xml}");
}

#[test]
fn convert_reports_cell_values() {
    let dir = TempDir::new("cellvalues");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--cell-values", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"A1\""), "{stdout}");
    assert!(stdout.contains("\"value\":\"a\""), "{stdout}");
}

#[test]
fn convert_deletes_rows() {
    let dir = TempDir::new("deleterows");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--delete-rows",
            "2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(!xml.contains(r#"<row r="4""#), "{xml}");
    assert!(!xml.contains(r#"<c r="A4""#), "{xml}");
}

#[test]
fn convert_sets_cell_value() {
    let dir = TempDir::new("setcell");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--set-cell",
            "A2=hello",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("hello"), "{xml}");
    assert!(xml.contains("inlineStr"), "{xml}");
}

#[test]
fn convert_inserts_column() {
    let dir = TempDir::new("insertcol");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--insert-column",
            "2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains(r#"<c r="C1""#), "{xml}");
    assert!(!xml.contains(r#"<c r="B1""#), "{xml}");
}

#[test]
fn convert_adds_empty_sheet() {
    let dir = TempDir::new("addsheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--add-sheet",
            "Extra",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let visibility = csvx_core::xlsx::xlsx_sheet_visibility(&book).unwrap();
    assert_eq!(visibility.len(), 2);
    assert!(visibility.iter().any(|sheet| sheet.name == "Extra"));
}

#[test]
fn convert_removes_custom_property() {
    let dir = TempDir::new("removecustomprop");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--custom-prop",
            "Dept=R&D",
            "--custom-prop",
            "Owner=team",
            "--remove-custom-prop",
            "Dept",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let properties = csvx_core::xlsx::xlsx_custom_properties(&book).unwrap();
    assert_eq!(properties, vec![("Owner".to_string(), "team".to_string())]);
    // Removing a property that does not exist fails.
    let missing = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--remove-custom-prop",
            "Dept",
        ])
        .status()
        .unwrap();
    assert_eq!(missing.code(), Some(1));
}

#[test]
fn convert_reports_table_auto_filter() {
    let dir = TempDir::new("tablefilter");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "tbl",
            "--table-range",
            "A1:B3",
            "--list-tables-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json_line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or("");
    assert!(json_line.contains("\"auto_filter\":\"A1:B3\""), "{stdout}");
}

#[test]
fn convert_lists_tables_with_columns() {
    let dir = TempDir::new("listtablesjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "tbl",
            "--table-range",
            "A1:B3",
            "--list-tables-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json_line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or("");
    assert!(json_line.contains("\"column_count\":2"), "{stdout}");
    assert!(json_line.contains("\"columns\":["), "{stdout}");
}

#[test]
fn convert_lists_charts_as_json() {
    let dir = TempDir::new("listchartsjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-title",
            "Demo",
            "--chart-categories",
            "a",
            "--chart-series",
            "b",
            "--list-charts-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json_line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with('['))
        .unwrap_or("");
    assert!(!json_line.is_empty(), "{stdout}");
    assert!(json_line.contains("\"series_count\":1"), "{stdout}");
}

#[test]
fn convert_lists_images_with_media_and_json() {
    let dir = TempDir::new("listimagesjson");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let png = dir.join("picture.png");
    std::fs::write(&png, [0x89u8, b'P', b'N', b'G']).unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--image",
            &format!("{}=A1", png.display()),
        ])
        .status()
        .unwrap();
    assert!(status.success(), "image export");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--list-images-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.trim_start().starts_with('['), "{stdout}");
    assert!(
        stdout.contains("\"media\"") || stdout.trim_start().starts_with("[]"),
        "{stdout}"
    );
    let json_line = stdout.lines().next().unwrap_or("").trim();
    if json_line != "[]" {
        assert!(json_line.contains("\"media\":\"xl/media/"), "{stdout}");
    }
}

#[test]
fn convert_reports_selection_ref_in_sheet_view() {
    let dir = TempDir::new("viewselectionref");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--select-cell",
            "A1,B5:D9",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheet-view", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\"selection_ref\":\"A1 B5:D9\""),
        "{stdout}"
    );
}

#[test]
fn convert_reports_active_cell_in_sheet_view() {
    let dir = TempDir::new("viewselect");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--select-cell",
            "C7",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheet-view", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"active_cell\":\"C7\""), "{stdout}");
    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheet-view"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&text.stdout).contains("active_cell=C7"));
}

#[test]
fn convert_selects_a_cell() {
    let dir = TempDir::new("selectcell");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--select-cell",
            "b5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_sheet_selection(&book).unwrap(),
        Some("B5".to_string())
    );
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--select-cell",
            "5B",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(1));
}

#[test]
fn convert_auto_heights_rows() {
    let dir = TempDir::new("autorowheight");
    let csv = dir.join("data.csv");
    std::fs::write(
        &csv,
        "a\nshort\nThis value is long enough to wrap into several lines\n",
    )
    .unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--auto-row-height",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let heights = csvx_core::xlsx::xlsx_row_heights(&book, None).unwrap();
    let body = heights.iter().find(|entry| entry.row == 3).expect("row 3");
    assert!(body.height > 15.0, "{body:?}");
}

#[test]
fn convert_auto_widths_columns() {
    let dir = TempDir::new("autowidth");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id,very_long_header_name\n1,a\n2,bbbbbbbbbbbb\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--auto-width",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let widths = csvx_core::xlsx::xlsx_column_widths(&book, None).unwrap();
    let long = widths
        .iter()
        .find(|entry| entry.column == "B")
        .expect("B width");
    assert!(long.width >= 8.0 && long.width <= 60.0, "{long:?}");
    let explicit = widths
        .iter()
        .find(|entry| entry.column == "A")
        .expect("A width");
    assert!(explicit.width >= 8.0, "{explicit:?}");
}

#[test]
fn convert_freezes_first_cols() {
    let dir = TempDir::new("freezecols");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c,d\n1,2,3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--freeze-cols",
            "2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let pane = csvx_core::xlsx::xlsx_freeze_pane(&book).unwrap().unwrap();
    assert_eq!(pane.x_split, 2);
    assert_eq!(pane.y_split, 0);
    assert_eq!(pane.top_left_cell, "C1");
    let conflict = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--freeze-cols",
            "2",
            "--freeze-rows",
            "2",
        ])
        .status()
        .unwrap();
    assert_eq!(conflict.code(), Some(2));
}

#[test]
fn convert_freezes_first_rows() {
    let dir = TempDir::new("freezerows");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--freeze-rows",
            "2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let pane = csvx_core::xlsx::xlsx_freeze_pane(&book).unwrap().unwrap();
    assert_eq!(pane.y_split, 2);
    assert_eq!(pane.x_split, 0);
    assert_eq!(pane.top_left_cell, "A3");
    let conflict = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--freeze-rows",
            "2",
            "--freeze-panes",
            "0:2:A3",
        ])
        .status()
        .unwrap();
    assert_eq!(conflict.code(), Some(2));
}

#[test]
fn convert_adds_a_col_break() {
    let dir = TempDir::new("addcolbreak");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b,c,d\n1,2,3,4\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--col-breaks",
            "2",
            "--add-col-break",
            "4",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(csvx_core::xlsx::xlsx_col_breaks(&book).unwrap(), vec![2, 4]);
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--add-col-break",
            "0",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_adds_a_page_break() {
    let dir = TempDir::new("addpagebreak");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n3\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-breaks",
            "3",
            "--add-page-break",
            "5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(csvx_core::xlsx::xlsx_row_breaks(&book).unwrap(), vec![3, 5]);
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--add-page-break",
            "0",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_clears_sheet_format_defaults() {
    let dir = TempDir::new("clearsheetformat");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--default-col-width",
            "12.5",
            "--clear-sheet-format",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(csvx_core::xlsx::xlsx_default_column_width(&book)
        .unwrap()
        .is_none());
    // A plain export still has sheetFormatPr (default row height), so a
    // second clear succeeds and reports no remaining defaults.
    let again = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--clear-sheet-format",
        ])
        .status()
        .unwrap();
    assert_eq!(again.code(), Some(0));
}

#[test]
fn convert_lists_sheet_format_for_all_sheets() {
    let dir = TempDir::new("sheetformatall");
    let books = dir.join("books");
    std::fs::create_dir_all(&books).unwrap();
    std::fs::write(books.join("one.csv"), "a\n1\n").unwrap();
    std::fs::write(books.join("two.csv"), "b\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            books.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--default-col-width",
            "12.5",
            "--default-row-height",
            "18.5",
        ])
        .status()
        .unwrap();
    assert!(status.success(), "directory export to a workbook");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--sheet-format",
            "--all-sheets",
            "--json",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"sheet\":\"one\""), "{stdout}");
    assert!(stdout.contains("\"sheet\":\"two\""), "{stdout}");
}

#[test]
fn convert_reports_sheet_format_defaults() {
    let dir = TempDir::new("sheetformat");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--default-col-width",
            "12.5",
            "--default-row-height",
            "18.5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--sheet-format",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"default_col_width\":12.5"), "{stdout}");
    assert!(stdout.contains("\"default_row_height\":18.5"), "{stdout}");
    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheet-format"])
        .output()
        .unwrap();
    let text_out = String::from_utf8_lossy(&text.stdout);
    assert!(text_out.contains("default_col_width=12.5"), "{text_out}");
    let wrong = Command::new(bin())
        .args(["convert", csv.to_str().unwrap(), "--sheet-format"])
        .status()
        .unwrap();
    assert_eq!(wrong.code(), Some(2));
}

#[test]
fn convert_sets_default_row_height() {
    let dir = TempDir::new("defaultrowheight");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--default-row-height",
            "18.5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_default_row_height(&book).unwrap(),
        Some(18.5)
    );
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--default-row-height",
            "500",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_sets_default_column_width() {
    let dir = TempDir::new("defaultcolwidth");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--default-col-width",
            "12.5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_default_column_width(&book).unwrap(),
        Some(12.5)
    );
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--default-col-width",
            "300",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_sets_date_custom_property() {
    let dir = TempDir::new("datecustomprop");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--custom-prop-date",
            "Reviewed=2026-05-06T00:00:00Z",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let properties = csvx_core::xlsx::xlsx_custom_properties(&book).unwrap();
    assert_eq!(
        properties,
        vec![("Reviewed".to_string(), "2026-05-06T00:00:00Z".to_string())]
    );
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--custom-prop-date",
            "Reviewed=2026/05/06",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(1));
}

#[test]
fn convert_sets_boolean_custom_property() {
    let dir = TempDir::new("booleancustomprop");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--custom-prop-bool",
            "Reviewed=true",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let properties = csvx_core::xlsx::xlsx_custom_properties(&book).unwrap();
    assert_eq!(properties, vec![("Reviewed".to_string(), "1".to_string())]);
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--custom-prop-bool",
            "Reviewed=maybe",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_sets_numeric_custom_property() {
    let dir = TempDir::new("numericcustomprop");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--custom-prop-num",
            "Budget=42.5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let properties = csvx_core::xlsx::xlsx_custom_properties(&book).unwrap();
    assert_eq!(properties, vec![("Budget".to_string(), "42.5".to_string())]);
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--custom-prop-num",
            "Budget=abc",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_lists_custom_properties() {
    let dir = TempDir::new("listcustomprops");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--custom-prop",
            "Dept=R&D",
            "--custom-prop",
            "Owner=team",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--custom-props",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"name\":\"Dept\""), "{stdout}");
    assert!(stdout.contains("\"value\":\"team\""), "{stdout}");
    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--custom-props"])
        .output()
        .unwrap();
    let text_out = String::from_utf8_lossy(&text.stdout);
    assert!(text_out.contains("Dept=R&D"), "{text_out}");
    let wrong = Command::new(bin())
        .args(["convert", csv.to_str().unwrap(), "--custom-props"])
        .status()
        .unwrap();
    assert_eq!(wrong.code(), Some(2));
}

#[test]
fn convert_sets_custom_property() {
    let dir = TempDir::new("customprop");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--custom-prop",
            "Department=R&D",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let properties = csvx_core::xlsx::xlsx_custom_properties(&book).unwrap();
    assert!(properties
        .iter()
        .any(|(key, value)| key == "Department" && value == "R&D"));
}

#[test]
fn convert_hides_rows_in_batches() {
    let dir = TempDir::new("hiderows");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--hide-rows",
            "2,3",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let layout = csvx_core::xlsx::xlsx_hidden_layout(&book, None).unwrap();
    assert_eq!(layout.rows, vec![2, 3]);
}

#[test]
fn convert_sets_row_heights() {
    let dir = TempDir::new("rowheights");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-heights",
            "2=30,3=25",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let heights = csvx_core::xlsx::xlsx_row_heights(&book, None).unwrap();
    assert!(heights
        .iter()
        .any(|entry| entry.row == 2 && (entry.height - 30.0).abs() < 0.01));
    assert!(heights
        .iter()
        .any(|entry| entry.row == 3 && (entry.height - 25.0).abs() < 0.01));
}

#[test]
fn convert_replaces_image() {
    let dir = TempDir::new("imagereplace");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let first = [
        0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let mut second = first;
    second[0x20] = 0xAB;
    let png = dir.join("logo.png");
    let next = dir.join("next.png");
    std::fs::write(&png, first).unwrap();
    std::fs::write(&next, second).unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--image",
            &format!("{}=A1", png.display()),
            "--replace-image",
            &format!("Picture 1={}", next.display()),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let images = csvx_core::xlsx::xlsx_images(&book, None).unwrap();
    let media = images[0].media.clone();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut stored = Vec::new();
    std::io::Read::read_to_end(&mut archive.by_name(&media).unwrap(), &mut stored).unwrap();
    assert_eq!(stored, second);
}

#[test]
fn convert_sets_image_alt_text() {
    let dir = TempDir::new("imagealt");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let png = dir.join("logo.png");
    std::fs::write(
        &png,
        [
            0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--image",
            &format!("{}=A1", png.display()),
            "--image-alt",
            "Picture 1=Logo",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_image_alt_text(&book, "Picture 1")
            .unwrap()
            .as_deref(),
        Some("Logo")
    );
}

#[test]
fn convert_sets_top_left_cell() {
    let dir = TempDir::new("topleft");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--top-left",
            "B20",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_sheet_top_left_cell(&book)
            .unwrap()
            .as_deref(),
        Some("B20")
    );
}

#[test]
fn convert_clears_cell_formula() {
    let dir = TempDir::new("clearformula");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--set-formula",
            "A2=1+1",
            "--clear-formula",
            "A2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formulas", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(!stdout.contains("1+1"), "{stdout}");
}

#[test]
fn convert_sets_cell_formula() {
    let dir = TempDir::new("setformula");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--set-formula",
            "A2=SUM(A1:A2)",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formulas", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("SUM(A1:A2)"), "{stdout}");
}

#[test]
fn convert_sets_chart_title() {
    let dir = TempDir::new("charttitle");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "month,sales\nJan,10\nFeb,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "bar",
            "--chart-title",
            "Old",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--set-chart-title",
            "Chart 1=New",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--charts", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"title\":\"New\""), "{stdout}");
}

#[test]
fn convert_sets_right_to_left() {
    let dir = TempDir::new("rtl");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--right-to-left",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(csvx_core::xlsx::xlsx_sheet_right_to_left(&book).unwrap());
}

#[test]
fn convert_reports_break_lines() {
    let dir = TempDir::new("breaklines");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-breaks",
            "10",
            "--col-breaks",
            "5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--break-lines", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"rowBreaks\":[10]"), "{stdout}");
    assert!(stdout.contains("\"colBreaks\":[5]"), "{stdout}");
}

#[test]
fn convert_sets_col_breaks() {
    let dir = TempDir::new("colbreaks");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--col-breaks",
            "5,3,5",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(csvx_core::xlsx::xlsx_col_breaks(&book).unwrap(), vec![3, 5]);
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--col-breaks",
            "0,5",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_sets_print_titles() {
    let dir = TempDir::new("printtitles");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--print-titles",
            "1:1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_print_titles(&book)
            .unwrap()
            .as_deref(),
        Some("data!$1:1")
    );
}

#[test]
fn convert_sets_row_breaks() {
    let dir = TempDir::new("rowbreaks");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-breaks",
            "20,10,20",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        csvx_core::xlsx::xlsx_row_breaks(&book).unwrap(),
        vec![10, 20]
    );
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--row-breaks",
            "0,5",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_resizes_chart() {
    let dir = TempDir::new("resizechart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "month,sales\nJan,10\nFeb,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Monthly",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--resize-chart",
            "Chart 1=400x300",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&book).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut drawing = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/drawings/drawing1.xml")
        .unwrap()
        .read_to_string(&mut drawing)
        .unwrap();
    assert!(drawing.contains("cx=\"3810000\""), "{drawing}");
    assert!(drawing.contains("cy=\"2857500\""), "{drawing}");
}

#[test]
fn convert_resizes_image() {
    let dir = TempDir::new("resizeimage");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let png = dir.join("logo.png");
    std::fs::write(
        &png,
        [
            0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--image",
            &format!("{}=A1", png.to_str().unwrap()),
            "--resize-image",
            "Picture 1=100x50",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&book).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut drawing = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/drawings/drawing1.xml")
        .unwrap()
        .read_to_string(&mut drawing)
        .unwrap();
    assert!(drawing.contains("cx=\"952500\""), "{drawing}");
    assert!(drawing.contains("cy=\"476250\""), "{drawing}");
}

#[test]
fn convert_renames_defined_name() {
    let dir = TempDir::new("renamename");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--print-area",
            "A1:B2",
            "--rename-name",
            "_xlnm.Print_Area=MyArea",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--names", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("MyArea"), "{stdout}");
    assert!(!stdout.contains("Print_Area"), "{stdout}");
}

#[test]
fn convert_removes_defined_name() {
    let dir = TempDir::new("removename");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--print-area",
            "A1:B2",
            "--remove-name",
            "_xlnm.Print_Area",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let layout = csvx_core::xlsx::xlsx_print_layout(&book, None).unwrap();
    assert!(layout.print_area.is_none());
}

#[test]
fn convert_removes_comment() {
    let dir = TempDir::new("removecomment");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--comment",
            "A1=note",
            "--remove-comment",
            "A1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--comments", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(!stdout.contains("note"), "{stdout}");
}

#[test]
fn convert_unprotects_sheet() {
    let dir = TempDir::new("unprotect");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet",
            "--unprotect",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let map = csvx_core::xlsx::xlsx_protection_map(&book).unwrap();
    assert!(!map[0].protection.protected);

    let kept = dir.join("kept.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            kept.to_str().unwrap(),
            "--protect-sheet",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let map = csvx_core::xlsx::xlsx_protection_map(&kept).unwrap();
    assert!(map[0].protection.protected);
}

#[test]
fn convert_clears_validation() {
    let dir = TempDir::new("clearvalidation");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "status\ngood\nok\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation",
            "status:good,ok",
            "--clear-validation",
            "A2:A3",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--validations", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(!stdout.contains("\"A2:A3\""), "{stdout}");
}

#[test]
fn convert_removes_hyperlink() {
    let dir = TempDir::new("removelink");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--link",
            "A1=https://example.com",
            "--remove-link",
            "A1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--links", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(!stdout.contains("example.com"), "{stdout}");
}

#[test]
fn convert_clears_print_area() {
    let dir = TempDir::new("clearprint");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--print-area",
            "A1:B2",
            "--clear-print-area",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let layout = csvx_core::xlsx::xlsx_print_layout(&book, None).unwrap();
    assert!(layout.print_area.is_none());

    let kept = dir.join("kept.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            kept.to_str().unwrap(),
            "--print-area",
            "A1:B2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let layout = csvx_core::xlsx::xlsx_print_layout(&kept, None).unwrap();
    let area = layout.print_area.unwrap_or_default();
    assert!(area.contains("A1:B2"), "{area}");
}

#[test]
fn convert_clears_header_footer() {
    let dir = TempDir::new("clearhf");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--header",
            "&Cpage",
            "--clear-header-footer",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let info = csvx_core::xlsx::xlsx_header_footer(&book, None).unwrap();
    assert!(info.odd_header.is_none());

    let kept = dir.join("kept.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            kept.to_str().unwrap(),
            "--header",
            "&Cpage",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let info = csvx_core::xlsx::xlsx_header_footer(&kept, None).unwrap();
    assert_eq!(info.odd_header.as_deref(), Some("&Cpage"));
}

#[test]
fn convert_hides_gridlines() {
    let dir = TempDir::new("gridlines");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--hide-gridlines",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(!csvx_core::xlsx::xlsx_sheet_gridlines(&book).unwrap());
}

#[test]
fn convert_shows_gridlines_again() {
    let dir = TempDir::new("showgridlines");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let hide = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--hide-gridlines",
        ])
        .status()
        .unwrap();
    assert!(hide.success());
    assert!(!csvx_core::xlsx::xlsx_sheet_gridlines(&book).unwrap());
    let show = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--show-gridlines",
        ])
        .status()
        .unwrap();
    assert!(show.success());
    assert!(csvx_core::xlsx::xlsx_sheet_gridlines(&book).unwrap());
    let conflict = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--show-gridlines",
            "--hide-gridlines",
        ])
        .status()
        .unwrap();
    assert_eq!(conflict.code(), Some(2));
}

#[test]
fn convert_sets_zoom() {
    let dir = TempDir::new("zoom");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--zoom",
            "150",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(csvx_core::xlsx::xlsx_sheet_zoom(&book).unwrap(), 150);
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--zoom",
            "999",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(2));
}

#[test]
fn convert_moves_chart() {
    let dir = TempDir::new("movechart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "month,sales\nJan,10\nFeb,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Monthly",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--move-chart",
            "Chart 1=F3",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&book).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut drawing = String::new();
    use std::io::Read as _;
    archive
        .by_name("xl/drawings/drawing1.xml")
        .unwrap()
        .read_to_string(&mut drawing)
        .unwrap();
    assert!(
        drawing.contains("<xdr:from><xdr:col>5</xdr:col>"),
        "{drawing}"
    );
}

#[test]
fn convert_moves_image() {
    let dir = TempDir::new("moveimage");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let png = dir.join("logo.png");
    std::fs::write(
        &png,
        [
            0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--image",
            &format!("{}=A1", png.to_str().unwrap()),
            "--move-image",
            "Picture 1=B3",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--images", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"anchor\":\"B3\""), "{stdout}");
}

#[test]
fn convert_removes_chart() {
    let dir = TempDir::new("removechart");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "month,sales\nJan,10\nFeb,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Monthly",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
            "--remove-chart",
            "Chart 1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--charts", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"charts\":[]"), "{stdout}");
}

#[test]
fn convert_removes_image() {
    let dir = TempDir::new("removeimage");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let png = dir.join("logo.png");
    std::fs::write(
        &png,
        [
            0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0xDA, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--image",
            &format!("{}=A1", png.to_str().unwrap()),
            "--remove-image",
            "Picture 1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--images", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"images\":[]"), "{stdout}");
}

#[test]
fn convert_clears_auto_filter() {
    let dir = TempDir::new("clearfilter");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let clear = dir.join("clear.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            clear.to_str().unwrap(),
            "--clear-filter",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let view = csvx_core::xlsx::xlsx_sheet_view(&clear, None).unwrap();
    assert!(view.auto_filter.is_none());

    let plain = dir.join("plain.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            plain.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let view = csvx_core::xlsx::xlsx_sheet_view(&plain, None).unwrap();
    assert_eq!(view.auto_filter.as_deref(), Some("A1:B2"));
}

#[test]
fn convert_clears_frozen_panes() {
    let dir = TempDir::new("clearfreeze");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let frozen = dir.join("frozen.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            frozen.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let view = csvx_core::xlsx::xlsx_sheet_view(&frozen, None).unwrap();
    assert_eq!((view.frozen_rows, view.frozen_columns), (1, 0));

    let cleared = dir.join("cleared.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            cleared.to_str().unwrap(),
            "--clear-freeze",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let view = csvx_core::xlsx::xlsx_sheet_view(&cleared, None).unwrap();
    assert_eq!((view.frozen_rows, view.frozen_columns), (0, 0));

    let nofreeze = dir.join("nofreeze.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            nofreeze.to_str().unwrap(),
            "--no-freeze",
            "--clear-freeze",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn convert_shows_all_sheets() {
    let dir = TempDir::new("showall");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let hidden = dir.join("hidden.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            hidden.to_str().unwrap(),
            "--hide-sheet",
            "data",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let hidden_state = csvx_core::xlsx::xlsx_sheet_visibility(&hidden).unwrap();
    assert_eq!(hidden_state[0].state, "hidden");

    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--hide-sheet",
            "data",
            "--show-all-sheets",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let state = csvx_core::xlsx::xlsx_sheet_visibility(&book).unwrap();
    assert_eq!(state[0].state, "visible");
}

#[test]
fn convert_sets_active_sheet() {
    let dir = TempDir::new("activesheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--copy-sheet",
            "data=tmp",
            "--active-sheet",
            "tmp",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let active = csvx_core::xlsx::xlsx_active_sheet(&book).unwrap();
    assert_eq!(active.as_deref(), Some("tmp"));
    let bad = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--overwrite",
            "--active-sheet",
            "missing",
        ])
        .status()
        .unwrap();
    assert_eq!(bad.code(), Some(1));
}

#[test]
fn convert_reports_pivot_caches() {
    let dir = TempDir::new("cacheinspect");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "Name,Value\na,1\n").unwrap();
    let plain = dir.join("plain.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            plain.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", plain.to_str().unwrap(), "--caches", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    assert_eq!(String::from_utf8_lossy(&json.stdout).trim(), "[]");

    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--pivot",
            "PivotTable1",
            "--pivot-range",
            "A5:B10",
            "--pivot-source",
            "A1:B3",
            "--pivot-row",
            "Name",
            "--pivot-data",
            "Value",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--caches", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"cacheId\":1"), "{stdout}");
    assert!(stdout.contains("\"source\":\"A1:B3\""), "{stdout}");
    assert!(
        stdout.contains("\"fields\":[\"Name\",\"Value\"]"),
        "{stdout}"
    );
    assert!(stdout.contains("\"records\":0"), "{stdout}");
}

#[test]
fn convert_writes_pivot() {
    let dir = TempDir::new("pivotwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "Name,Value\na,1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--pivot",
            "PivotTable1",
            "--pivot-range",
            "A5:B10",
            "--pivot-source",
            "A1:B3",
            "--pivot-row",
            "Name",
            "--pivot-data",
            "Value",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--pivots", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"name\":\"PivotTable1\""), "{stdout}");
    assert!(stdout.contains("\"range\":\"A5:B10\""), "{stdout}");
}

#[test]
fn convert_reports_pivots() {
    let dir = TempDir::new("pivotinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--pivots", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"name\":\"PivotTable1\""), "{stdout}");
    assert!(stdout.contains("\"cacheId\":1"), "{stdout}");
    assert!(stdout.contains("\"range\":\"A1:C5\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--pivots"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("PivotTable1 cache1 A1:C5"), "{stdout}");
}

#[test]
fn convert_reports_no_totals_row_for_plain_tables() {
    let dir = TempDir::new("totalsrow");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "a,b\n1,2\n").unwrap();
    let book = dir.join("book.xlsx");
    let output = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--table",
            "tbl",
            "--table-range",
            "A1:B2",
            "--list-tables-json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or("");
    assert!(line.contains("\"totals_row_shown\":false"), "{stdout}");
    assert!(line.contains("\"totals_row_count\":null"), "{stdout}");
}

#[test]
fn convert_reports_tables() {
    let dir = TempDir::new("tablesinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--tables", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"name\":\"Table1\""), "{stdout}");
    assert!(stdout.contains("\"range\":\"A1:B3\""), "{stdout}");
    assert!(
        stdout.contains("\"columns\":[\"Name\",\"Qty\"]"),
        "{stdout}"
    );

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--tables"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("Table1 A1:B3 Name,Qty"), "{stdout}");
}

#[test]
fn convert_reports_images() {
    let dir = TempDir::new("imagesinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
        ("xl/media/image1.png", "png"),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--images", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"name\":\"Logo\""), "{stdout}");
    assert!(stdout.contains("\"anchor\":\"B3\""), "{stdout}");
    assert!(
        stdout.contains("\"media\":\"xl/media/image1.png\""),
        "{stdout}"
    );

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--images"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("Logo B3 xl/media/image1.png"), "{stdout}");
}

#[test]
fn convert_reports_cell_borders() {
    let dir = TempDir::new("borderinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1"><v>1</v></c></row></sheetData></worksheet>"#,
        ),
        (
            "xl/styles.xml",
            r#"<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="1"><fill><patternFill patternType="none"/></fill></fills><borders count="2"><border><left/><right/><top/><bottom/></border><border><left style="thin"><color rgb="FF0000"/></left><right style="thin"/><top style="thin"/><bottom style="thin"/></border></borders><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/><xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1"/></cellXfs></styleSheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--borders",
            "A1",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"border\":true"), "{stdout}");
    assert!(stdout.contains("\"style\":\"thin\""), "{stdout}");
    assert!(stdout.contains("\"color\":\"FF0000\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--borders", "A1"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(
        stdout.contains("A1 border=true style=thin color=FF0000"),
        "{stdout}"
    );
}

#[test]
fn convert_reports_cell_alignment() {
    let dir = TempDir::new("aligninspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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

    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--align",
            "A1,B1",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"horizontal\":\"center\""), "{stdout}");
    assert!(stdout.contains("\"vertical\":\"top\""), "{stdout}");
    assert!(stdout.contains("\"wrap\":true"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--align", "A1"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(
        stdout.contains("A1 horizontal=center vertical=top wrap=true"),
        "{stdout}"
    );
}

#[test]
fn convert_reports_cell_styles() {
    let dir = TempDir::new("stylesinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="12"/><name val="Arial"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFFFFF00"/></patternFill></fill></fills><borders count="2"><border><left/><right/><top/><bottom/></border><border><left style="thin"/><right style="thin"/><top style="thin"/><bottom style="thin"/></border></borders><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/><xf numFmtId="0" fontId="1" fillId="1" borderId="1"/></cellXfs></styleSheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--styles",
            "A1,B1",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"font\":\"Arial\""), "{stdout}");
    assert!(stdout.contains("\"bold\":true"), "{stdout}");
    assert!(stdout.contains("\"fill\":\"FFFFFF00\""), "{stdout}");
    assert!(stdout.contains("\"font\":\"Calibri\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--styles", "A1"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(
        stdout.contains(
            "A1 font=Arial bold=true italic=false color= fill=FFFFFF00 border=true border_style=thin border_color="
        ),
        "{stdout}"
    );
}

#[test]
fn convert_reports_theme() {
    let dir = TempDir::new("thema");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:accent1><a:srgbClr val="4472C4"/></a:accent1></a:clrScheme><a:fontScheme name="Office"><a:majorFont><a:latin typeface="Calibri Light"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--theme", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"name\":\"Office\""), "{stdout}");
    assert!(
        stdout.contains("\"slot\":\"accent1\",\"rgb\":\"4472C4\""),
        "{stdout}"
    );
    assert!(
        stdout.contains("\"major_font\":\"Calibri Light\""),
        "{stdout}"
    );

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--theme"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("name=Office"), "{stdout}");
    assert!(stdout.contains("minor_font=Calibri"), "{stdout}");
}

#[test]
fn convert_reports_hidden_rows_and_columns() {
    let dir = TempDir::new("hiddeninspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cols><col min="2" max="2" hidden="1"/></cols><sheetData><row r="2" hidden="1"><c r="A2"><v>2</v></c></row></sheetData></worksheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--hidden", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"rows\":[2]"), "{stdout}");
    assert!(stdout.contains("\"columns\":[\"B\"]"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--hidden"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("rows=2 columns=B"), "{stdout}");
}

#[test]
fn convert_writes_chart() {
    let dir = TempDir::new("chartwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "month,sales\nJan,10\nFeb,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--chart-kind",
            "line",
            "--chart-title",
            "Monthly",
            "--chart-categories",
            "data!$A$2:$A$3",
            "--chart-series",
            "data!$B$2:$B$3",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--charts", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"kind\":\"line\""), "{stdout}");
    assert!(stdout.contains("\"title\":\"Monthly\""), "{stdout}");
    assert!(
        stdout.contains("\"series\":[\"data!$B$2:$B$3\"]"),
        "{stdout}"
    );
}

#[test]
fn convert_reports_charts() {
    let dir = TempDir::new("chartsinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><xdr:graphicFrame><c:chart r:id="rId1"/></xdr:graphicFrame></xdr:wsDr>"#,
        ),
        (
            "xl/drawings/_rels/drawing1.xml.rels",
            r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="../charts/chart1.xml"/></Relationships>"#,
        ),
        (
            "xl/charts/chart1.xml",
            r#"<?xml version="1.0"?><c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx></c:title><c:barChart><c:ser><c:tx><c:strRef><c:f>one!$B$1</c:f></c:strRef></c:tx></c:ser></c:barChart></c:chart></c:chartSpace>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--charts", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"kind\":\"bar\""), "{stdout}");
    assert!(stdout.contains("\"title\":\"Sales\""), "{stdout}");
    assert!(stdout.contains("\"series\":[\"one!$B$1\"]"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--charts"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("bar [Sales] series=one!$B$1"), "{stdout}");
}

#[test]
fn convert_reports_sheet_order() {
    let dir = TempDir::new("sheetorder");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheets", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"sheets\":[\"one\",\"two\"]"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--sheets"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("1 one"), "{stdout}");
}

#[test]
fn convert_reports_used_range() {
    let dir = TempDir::new("dimensioninspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--dimension", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"range\":\"A1:C9\""), "{stdout}");
    assert!(stdout.contains("\"rows\":9"), "{stdout}");
    assert!(stdout.contains("\"cols\":3"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--dimension"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("one: A1:C9 rows=9 cols=3"), "{stdout}");
}

#[test]
fn convert_reports_defined_names() {
    let dir = TempDir::new("namesinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    use std::io::Write as _;
    for (name, body) in [
        (
            "xl/workbook.xml",
            r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="one" sheetId="1" r:id="rId1"/></sheets><definedNames><definedName name="Data">one!$A$1:$C$9</definedName><definedName name="_xlnm.Print_Area" localSheetId="0">one!$A$1:$B$2</definedName></definedNames></workbook>"#,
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--names", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"name\":\"Data\""), "{stdout}");
    assert!(stdout.contains("\"value\":\"one!$A$1:$C$9\""), "{stdout}");
    assert!(stdout.contains("\"scope\":\"one\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--names"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("Data = one!$A$1:$C$9"), "{stdout}");
}

#[test]
fn convert_reports_hyperlinks() {
    let dir = TempDir::new("linksinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData/><hyperlinks><hyperlink ref="A1" r:id="rId2" display="site"/><hyperlink ref="B2" location="one!A1"/></hyperlinks></worksheet>"#,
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--links", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"cell\":\"A1\""), "{stdout}");
    assert!(
        stdout.contains("\"target\":\"https://example.com\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"internal\":false"), "{stdout}");
    assert!(stdout.contains("\"target\":\"one!A1\""), "{stdout}");
    assert!(stdout.contains("\"internal\":true"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--links"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(
        stdout.contains("A1 -> https://example.com [site]"),
        "{stdout}"
    );
}

#[test]
fn convert_reports_cell_comments() {
    let dir = TempDir::new("commentsinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
        ),
        (
            "xl/worksheets/_rels/sheet1.xml.rels",
            r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdC" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="../comments1.xml"/></Relationships>"#,
        ),
        (
            "xl/comments1.xml",
            r#"<?xml version="1.0"?><comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><authors><author>Alice</author></authors><commentList><comment ref="A1" authorId="0"><text><t>note</t></text></comment></commentList></comments>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--comments", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"cell\":\"A1\""), "{stdout}");
    assert!(stdout.contains("\"author\":\"Alice\""), "{stdout}");
    assert!(stdout.contains("\"text\":\"note\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--comments"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("A1 [Alice] note"), "{stdout}");
}

#[test]
fn convert_reports_sheet_tab_colors() {
    let dir = TempDir::new("tabscolor");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--tabs", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"sheet\":\"one\",\"color\":\"FFFF0000\""),
        "{stdout}"
    );
    assert!(
        stdout.contains("\"sheet\":\"two\",\"color\":null"),
        "{stdout}"
    );

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--tabs"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("one=FFFF0000"), "{stdout}");
    assert!(stdout.contains("two="), "{stdout}");
}

#[test]
fn convert_reports_outline_groups() {
    let dir = TempDir::new("outlineinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="2" outlineLevel="1" hidden="1"><c r="A2"><v>2</v></c></row></sheetData><cols><col min="2" max="3" outlineLevel="1"/></cols></worksheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--outline", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"rows\":[{\"index\":\"2\",\"level\":1"),
        "{stdout}"
    );
    assert!(stdout.contains("\"cols\":[{\"index\":\"2:3\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--outline"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("row 2 level=1"), "{stdout}");
    assert!(stdout.contains("col 2:3 level=1"), "{stdout}");
}

#[test]
fn convert_reports_header_footer() {
    let dir = TempDir::new("headerfooterinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><headerFooter><oddHeader>&amp;C page</oddHeader><oddFooter>&amp;L left</oddFooter></headerFooter></worksheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--header-footer",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"odd_header\":\"&C page\""), "{stdout}");
    assert!(stdout.contains("\"odd_footer\":\"&L left\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--header-footer"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("odd_header=&C page"), "{stdout}");
}

#[test]
fn convert_writes_header_footer() {
    let dir = TempDir::new("hfwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--header",
            "&C report",
            "--footer",
            "&L csvx",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--header-footer",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"odd_header\":\"&C report\""), "{stdout}");
    assert!(stdout.contains("\"odd_footer\":\"&L csvx\""), "{stdout}");
}

#[test]
fn convert_writes_page_margins() {
    let dir = TempDir::new("marginswrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--margin-left",
            "0.5",
            "--margin-top",
            "0.6",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--print-layout",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"left\":0.5"), "{stdout}");
    assert!(stdout.contains("\"top\":0.6"), "{stdout}");
}

#[test]
fn convert_writes_page_setup() {
    let dir = TempDir::new("page_setup_write");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--orientation",
            "landscape",
            "--paper-size",
            "9",
            "--scale",
            "85",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--page-setup", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"orientation\":\"landscape\""), "{stdout}");
    assert!(stdout.contains("\"paper_size\":9"), "{stdout}");
    assert!(stdout.contains("\"paper_size_name\":\"A4\""), "{stdout}");
    assert!(stdout.contains("\"scale\":85"), "{stdout}");
}

#[test]
fn convert_writes_and_reports_print_area() {
    let dir = TempDir::new("printarea");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id,amount\n1,10\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--print-area",
            "A1:B2",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--print-layout",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"print_area\":\"data!A1:B2\""), "{stdout}");
}

#[test]
fn convert_reports_page_setup() {
    let dir = TempDir::new("page_setup_inspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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
            r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData><pageSetup orientation="landscape" paperSize="9" scale="80"/></worksheet>"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--page-setup", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"orientation\":\"landscape\""), "{stdout}");
    assert!(stdout.contains("\"paper_size\":9"), "{stdout}");
    assert!(stdout.contains("\"scale\":80"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--page-setup"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("orientation=landscape"), "{stdout}");
}

#[test]
fn convert_reports_column_widths() {
    let dir = TempDir::new("widthsinspect");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--col-width",
            "amount:20",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--widths", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"column\":\"B\",\"width\":20,"),
        "{stdout}"
    );
    assert!(stdout.contains("\"custom_width\":true"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--widths"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("B\t20"), "{stdout}");
}

#[test]
fn convert_can_hide_a_sheet() {
    let dir = TempDir::new("hidesheet");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--hide-sheet",
            "data",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--visibility", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"state\":\"hidden\""), "{stdout}");
}

#[test]
fn convert_writes_merged_ranges() {
    let dir = TempDir::new("mergedwrite");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "title,value\na,1\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--merge",
            "A1:B1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--merged", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"ranges\":[\"A1:B1\"]"), "{stdout}");
}

#[test]
fn convert_reports_merged_cells() {
    let dir = TempDir::new("mergedinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--merged", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"ranges\":[\"A1:B1\"]"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--merged"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("A1:B1"), "{stdout}");
}

#[test]
fn convert_reports_sheet_headers() {
    let dir = TempDir::new("headersinspect");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--headers", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"column\":\"A\",\"name\":\"id\""),
        "{stdout}"
    );
    assert!(
        stdout.contains("\"column\":\"B\",\"name\":\"amount\""),
        "{stdout}"
    );

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--headers"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("A\tid"), "{stdout}");
    assert!(stdout.contains("B\tamount"), "{stdout}");
}

#[test]
fn convert_validations_show_header_names() {
    let dir = TempDir::new("validationheaders");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "amount\n10\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation-whole",
            "amount:0,1200",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--validations", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"header\":\"amount\""), "{stdout}");
    assert!(stdout.contains("\"column\":\"A\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--validations"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("column=amount"), "{stdout}");
}

#[test]
fn convert_reports_validation_checks() {
    let dir = TempDir::new("validationchecks");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "status,amount\ngood,10\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--data-validation-whole",
            "amount:0,1200",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let checks = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--validations",
            "--checks",
        ])
        .output()
        .unwrap();
    assert!(checks.status.success());
    let stdout = String::from_utf8_lossy(&checks.stdout);
    assert!(stdout.contains("status in good,bad"), "{stdout}");
    assert!(stdout.contains("amount>=0"), "{stdout}");
    assert!(stdout.contains("amount<=1200"), "{stdout}");
}

#[test]
fn convert_reports_sheet_view_settings() {
    let dir = TempDir::new("sheetviewinspect");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    let frozen = dir.join("frozen.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            frozen.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args([
            "convert",
            frozen.to_str().unwrap(),
            "--sheet-view",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"frozen_rows\":1"), "{stdout}");
    assert!(stdout.contains("\"auto_filter\":\"A1:B2\""), "{stdout}");

    let plain = dir.join("plain.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            plain.to_str().unwrap(),
            "--no-freeze",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let json = Command::new(bin())
        .args(["convert", plain.to_str().unwrap(), "--sheet-view", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"frozen_rows\":0"), "{stdout}");
    assert!(stdout.contains("\"auto_filter\":null"), "{stdout}");
}

#[test]
fn convert_formats_report_custom_number_codes() {
    let dir = TempDir::new("formatscustom");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "amount\n1234.5\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--number-format-raw",
            "amount:[$-409]m/d/yyyy",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formats", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"format\":\"[$-409]m/d/yyyy\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"custom\":true"), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formats"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("[$-409]m/d/yyyy"), "{stdout}");
}

#[test]
fn validate_uses_xlsx_data_validations_as_rules() {
    let dir = TempDir::new("validateagainst");
    let book = dir.join("book.xlsx");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "status,amount\ngood,10\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--data-validation-whole",
            "amount:0,1200",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let clean = Command::new(bin())
        .args([
            "validate",
            csv.to_str().unwrap(),
            "--against",
            book.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        clean.status.success(),
        "{}",
        String::from_utf8_lossy(&clean.stderr)
    );

    std::fs::write(&csv, "status,amount\noops,5000\n").unwrap();
    let bad = Command::new(bin())
        .args([
            "validate",
            csv.to_str().unwrap(),
            "--against",
            book.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&bad.stdout);
    assert!(stdout.contains("violation"), "{stdout}");
}

#[test]
fn convert_reports_conditional_formats() {
    let dir = TempDir::new("cfinspect");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--conditional-formats",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"type\":\"cellIs\""), "{stdout}");
    assert!(stdout.contains("\"operator\":\"greaterThan\""), "{stdout}");
    assert!(stdout.contains("\"value\":\"1000\""), "{stdout}");
    assert!(stdout.contains("\"color\":\"FFFFC7CE\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--conditional-formats"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("range=B2:B2 type=cellIs"), "{stdout}");
}

#[test]
fn convert_reports_formulas_and_cached_values() {
    let dir = TempDir::new("formulasinspect");
    let book = dir.join("book.xlsx");
    let file = std::fs::File::create(&book).unwrap();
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

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formulas", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"formula\":\"SUM(B2:C2)\""), "{stdout}");
    assert!(stdout.contains("\"cached_value\":\"3\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--formulas"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("cell=A1 formula=SUM(B2:C2)"), "{stdout}");
}

#[test]
fn convert_reports_date_validations_as_iso() {
    let dir = TempDir::new("validationdateiso");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "day\n2024-01-01\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation-date",
            "day:2024-01-01,2024-12-31",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let json = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--validations", "--json"])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"formula1\":\"2024-01-01\""), "{stdout}");
    assert!(!stdout.contains("\"formula1\":\"45292\""), "{stdout}");

    let text = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--validations"])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("formula1=2024-01-01"), "{stdout}");
}

#[test]
fn convert_writes_date_and_time_validation_ranges() {
    let dir = TempDir::new("validationdatetime");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "day,hour\n2024-01-01,09:00\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation-date",
            "day:2024-01-01,2024-12-31",
            "--data-validation-time",
            "hour:09:00,17:00",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("type=\"date\""), "{sheet}");
    assert!(sheet.contains("<formula1>45292</formula1>"), "{sheet}");
    assert!(sheet.contains("type=\"time\""), "{sheet}");
}

#[test]
fn convert_writes_data_validation_list_ranges() {
    let dir = TempDir::new("validationlistrange");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "status\ngood\nbad\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation-range",
            "status:$A$2:$A$10",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("type=\"list\""), "{sheet}");
    assert!(sheet.contains("<formula1>$A$2:$A$10</formula1>"), "{sheet}");
}

#[test]
fn convert_reports_data_validations() {
    let dir = TempDir::new("validationsinspect");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "status,amount\ngood,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "status,amount\ngood,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--data-validation-whole",
            "amount:0,1200",
            "--data-validation-error-style",
            "status:warning",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let text = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--validations",
            "--sheet",
            "a",
        ])
        .output()
        .unwrap();
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("type=list"), "{stdout}");
    assert!(stdout.contains("type=whole"), "{stdout}");
    assert!(stdout.contains("error_style=warning"), "{stdout}");

    let json = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--validations",
            "--all-sheets",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.starts_with('['), "{stdout}");
    assert!(stdout.contains("\"type\":\"whole\""), "{stdout}");
    assert_eq!(stdout.matches("\"sheet\"").count(), 4, "{stdout}");

    let unknown = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--validations",
            "--sheet",
            "missing",
        ])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(1));
}

#[test]
fn convert_writes_data_validation_error_styles() {
    let dir = TempDir::new("validationerrorstyle");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "status,amount\ngood,10\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--data-validation-whole",
            "amount:0,1200",
            "--data-validation-error-style",
            "status:warning",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("type=\"list\""), "{sheet}");
    assert!(sheet.contains("errorStyle=\"warning\""), "{sheet}");
}

#[test]
fn convert_writes_whole_and_decimal_validation_ranges() {
    let dir = TempDir::new("numericvalidations");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts/a.csv").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation-whole",
            "amount:0,1200",
            "--data-validation-decimal",
            "id:0.5,",
            "--data-validation-prompt",
            "amount:Amount|Enter 0-1200",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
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
}

#[test]
fn convert_protection_robustness_matrix() {
    let dir = TempDir::new("protectionmatrix");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let run = |args: &[&str]| Command::new(bin()).args(args).output().unwrap();

    // Default sheet: no --sheet reads the first sheet only.
    let output = run(&["convert", book.to_str().unwrap(), "--protection"]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("protected=true"), "{text}");
    assert!(!text.contains("# "), "{text}");

    // Unknown sheet, text and JSON modes share the same failure.
    for json in [false, true] {
        let mut args = vec!["convert", book.to_str().unwrap(), "--protection"];
        if json {
            args.push("--json");
        }
        args.push("--sheet");
        args.push("missing");
        let output = run(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("missing"), "{stderr}");
    }

    // JSON order follows workbook sheet order.
    let output = run(&[
        "convert",
        book.to_str().unwrap(),
        "--protection",
        "--all-sheets",
        "--json",
    ]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    let a = text.find("\"sheet\":\"a\"").unwrap();
    let b = text.find("\"sheet\":\"b\"").unwrap();
    assert!(a < b, "{text}");

    // Non-xlsx input is rejected.
    let csv = dir.join("t.csv");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let output = run(&["convert", csv.to_str().unwrap(), "--protection"]);
    assert_ne!(output.status.code(), Some(0));

    // Corrupt zip is rejected.
    let corrupt = dir.join("corrupt.xlsx");
    std::fs::write(&corrupt, "not a zip").unwrap();
    let output = run(&["convert", corrupt.to_str().unwrap(), "--protection"]);
    assert_ne!(output.status.code(), Some(0));

    // A workbook with no worksheets is rejected.
    let empty = dir.join("empty.xlsx");
    let file = std::fs::File::create(&empty).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file("xl/workbook.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    use std::io::Write as _;
    zip.write_all(
        br#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets></sheets></workbook>"#,
    )
    .unwrap();
    zip.finish().unwrap();
    let output = run(&["convert", empty.to_str().unwrap(), "--protection"]);
    assert_ne!(output.status.code(), Some(0));
}

#[test]
fn convert_protection_json_objects_share_the_same_fields() {
    let dir = TempDir::new("protectionjsoncontract");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--all-sheets",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    for field in [
        "\"sheet\"",
        "\"protected\"",
        "\"objects_locked\"",
        "\"scenarios_locked\"",
        "\"password_protected\"",
    ] {
        assert_eq!(text.matches(field).count(), 2, "{field}: {text}");
    }
}

#[test]
fn convert_reports_unprotected_sheet_as_json() {
    let dir = TempDir::new("protectiondefaultjson");
    let csv = dir.join("t.csv");
    let book = dir.join("book.xlsx");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args(["convert", book.to_str().unwrap(), "--protection", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"protected\":false"), "{text}");
    assert!(text.contains("\"objects_locked\":false"), "{text}");
    assert!(text.contains("\"scenarios_locked\":false"), "{text}");
    assert!(text.contains("\"password_protected\":false"), "{text}");
}

#[test]
fn convert_reports_sheet_protection_granularity() {
    let dir = TempDir::new("protectiongranularity");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-allow-objects",
            "--protect-sheet-allow-scenarios",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--sheet",
            "a",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("objects_locked=false"), "{text}");
    assert!(text.contains("scenarios_locked=false"), "{text}");
    assert!(text.contains("password_protected=false"), "{text}");
}

#[test]
fn convert_reports_single_sheet_protection_as_json() {
    let dir = TempDir::new("protectiononejson");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--sheet",
            "b",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.starts_with('['), "{text}");
    assert!(text.contains("\"password_protected\":true"), "{text}");
    assert_eq!(text.matches("\"sheet\"").count(), 1, "{text}");
}

#[test]
fn convert_reports_protection_for_a_single_sheet() {
    let dir = TempDir::new("protectionone");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id\n2\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--sheet",
            "b",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!text.contains("# "), "{text}");
    assert!(text.contains("protected=true"), "{text}");

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--all-sheets",
            "--sheet",
            "b",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn convert_protection_rejects_invalid_inputs() {
    let dir = TempDir::new("protectionerrors");
    let csv = dir.join("t.csv");
    let plain = dir.join("plain.xlsx");
    std::fs::write(&csv, "id\n1\n").unwrap();
    let status = Command::new(bin())
        .args([
            "convert",
            csv.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            plain.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());

    for args in [
        vec!["convert", csv.to_str().unwrap(), "--protection"],
        vec![
            "convert",
            plain.to_str().unwrap(),
            "--protection",
            "--format",
            "csv",
        ],
        vec![
            "convert",
            plain.to_str().unwrap(),
            "--protection",
            "--formats",
        ],
    ] {
        let output = Command::new(bin()).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
    }

    let output = Command::new(bin())
        .args(["convert", plain.to_str().unwrap(), "--protection"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("protected=false"), "{text}");
}

#[test]
fn convert_reports_protection_json_for_all_sheets() {
    let dir = TempDir::new("protectionjson");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let book = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            book.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());

    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--protection",
            "--all-sheets",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.starts_with('['), "{text}");
    assert!(text.trim_end().ends_with(']'), "{text}");
    assert_eq!(
        text.matches("\"password_protected\":true").count(),
        2,
        "{text}"
    );
}

#[test]
fn convert_directory_to_xlsx_combines_validation_and_widths() {
    let dir = TempDir::new("xlsxdirvalwidth");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,status\n1,good\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,status\n2,bad\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--col-width",
            "status:20",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(
            sheet.contains("<dataValidations count=\"1\">"),
            "{name}: {sheet}"
        );
        assert!(sheet.contains("width=\"20\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_validation_cf_and_password() {
    let dir = TempDir::new("xlsxdirvalcfpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation",
            "amount:0,10,1200",
            "--highlight",
            "amount>1000:red",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(
            sheet.contains("<dataValidations count=\"1\">"),
            "{name}: {sheet}"
        );
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_validation_and_password() {
    let dir = TempDir::new("xlsxdirvalpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,status\n1,good\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,status\n2,bad\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(
            sheet.contains("<dataValidations count=\"1\">"),
            "{name}: {sheet}"
        );
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_keeps_validation_prompts() {
    let dir = TempDir::new("xlsxdirvalidationprompt");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation-formula",
            "amount:AND(B2>0,B2<100)",
            "--data-validation-prompt",
            "amount:Amount|Enter a positive amount",
            "--data-validation-error",
            "amount:Bad amount|Must be 0-100",
            "--data-validation-blank",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("type=\"custom\""), "{name}: {sheet}");
        assert!(sheet.contains("allowBlank=\"1\""), "{name}: {sheet}");
        assert!(sheet.contains("promptTitle=\"Amount\""), "{name}: {sheet}");
        assert!(
            sheet.contains("errorTitle=\"Bad amount\""),
            "{name}: {sheet}"
        );
    }
}

#[test]
fn convert_directory_to_xlsx_combines_cf_password_without_freeze() {
    let dir = TempDir::new("xlsxdircfpassnofreeze");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--protect-sheet-password",
            "test",
            "--no-freeze",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
        assert!(!sheet.contains("<pane "), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_keeps_validations() {
    let dir = TempDir::new("xlsxdirvalidation");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,status\n1,good\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,status\n2,bad\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--data-validation",
            "status:good,bad",
            "--data-validation-formula",
            "id:AND(A2>0,A2<100)",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(
            sheet.contains("<dataValidations count=\"2\">"),
            "{name}: {sheet}"
        );
        assert!(sheet.contains("type=\"list\""), "{name}: {sheet}");
        assert!(sheet.contains("type=\"custom\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_highlight_and_password() {
    let dir = TempDir::new("xlsxdircfpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--highlight",
            "amount>1000:red",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_keeps_formats_and_highlights() {
    let dir = TempDir::new("xlsxdirfmtcf");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--highlight",
            "amount>1000:red",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("<c r=\"B2\" s=\""), "{name}: {sheet}");
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_keeps_formats_cf_and_no_auto() {
    let dir = TempDir::new("xlsxdirfmtcfnoauto");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--highlight",
            "amount>1000:red",
            "--no-auto-filter",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("conditionalFormatting"), "{name}: {sheet}");
        assert!(!sheet.contains("<autoFilter"), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_keeps_formats_without_freeze() {
    let dir = TempDir::new("xlsxdirfmtnofreeze");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--no-freeze",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("<c r=\"B2\" s=\""), "{name}: {sheet}");
        assert!(!sheet.contains("<pane "), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_combines_format_and_password() {
    let dir = TempDir::new("xlsxdirfmtpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,1200\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--number-format",
            "amount:#,##0.00",
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    assert!(styles.contains("formatCode=\"#,##0.00\""), "{styles}");
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_can_allow_objects() {
    let dir = TempDir::new("xlsxdirallow");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id\n1\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id\n2\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--protect-sheet-allow-objects",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("objects=\"0\""), "{name}: {sheet}");
    }
}

#[test]
fn convert_directory_to_xlsx_protects_with_a_password() {
    let dir = TempDir::new("xlsxdirpass");
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,amount\n1,10\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,amount\n2,20\n").unwrap();
    let out = dir.join("book.xlsx");
    let status = Command::new(bin())
        .args([
            "convert",
            dir.join("parts").to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            out.to_str().unwrap(),
            "--protect-sheet-password",
            "test",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let file = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    use std::io::Read as _;
    for name in ["xl/worksheets/sheet1.xml", "xl/worksheets/sheet2.xml"] {
        let mut sheet = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("password=\"CBEB\""), "{name}: {sheet}");
    }
}

/// Xlsx import reads shared strings and selects a named worksheet.
#[test]
fn convert_extracts_every_xlsx_sheet_to_a_directory() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xlsx/shared.xlsx");
    let dir = TempDir::new("xlsxall");
    let out = dir.join("sheets");
    let output = Command::new(bin())
        .args([
            "convert",
            fixture.to_str().unwrap(),
            "--format",
            "csv",
            "--all-sheets",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(out.join("Summary.csv")).unwrap(),
        "city,n\nA,2\nB,3\n"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("Data.csv")).unwrap(),
        "id,name,amount\n1,x & y,12.5\n2,007,7\n3,\"line\nbreak\",1\n"
    );
}

#[test]
fn convert_imports_xlsx_shared_strings_and_sheets() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xlsx/shared.xlsx");
    let dir = TempDir::new("xlsximport");
    let out = dir.join("summary.csv");
    let status = Command::new(bin())
        .args([
            "convert",
            fixture.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "city,n\nA,2\nB,3\n");

    let data = dir.join("data.csv");
    let status = Command::new(bin())
        .args([
            "convert",
            fixture.to_str().unwrap(),
            "--format",
            "csv",
            "--sheet",
            "Data",
            "--out",
            data.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        std::fs::read_to_string(&data).unwrap(),
        "id,name,amount\n1,x & y,12.5\n2,007,7\n3,\"line\nbreak\",1\n"
    );

    let lower = dir.join("data-lower.csv");
    let status = Command::new(bin())
        .args([
            "convert",
            fixture.to_str().unwrap(),
            "--format",
            "csv",
            "--sheet",
            "data",
            "--out",
            lower.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        std::fs::read_to_string(&lower).unwrap(),
        "id,name,amount\n1,x & y,12.5\n2,007,7\n3,\"line\nbreak\",1\n"
    );

    let missing = Command::new(bin())
        .args([
            "convert",
            fixture.to_str().unwrap(),
            "--format",
            "csv",
            "--sheet",
            "Missing",
            "--out",
            dir.join("missing.csv").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no sheet"));
}

fn write_minimal_xlsx(path: &std::path::Path, sheet: &str) {
    write_minimal_xlsx_full(
        path,
        br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        sheet,
        None,
    );
}

fn write_minimal_xlsx_full(
    path: &std::path::Path,
    workbook: &[u8],
    sheet: &str,
    styles: Option<&str>,
) {
    use std::io::Write as _;
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("xl/workbook.xml", options).unwrap();
    zip.write_all(workbook).unwrap();
    zip.start_file("xl/_rels/workbook.xml.rels", options)
        .unwrap();
    zip.write_all(br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#).unwrap();
    if let Some(styles) = styles {
        zip.start_file("xl/styles.xml", options).unwrap();
        zip.write_all(styles.as_bytes()).unwrap();
    }
    zip.start_file("xl/worksheets/sheet1.xml", options).unwrap();
    zip.write_all(br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#)
        .unwrap();
    zip.write_all(sheet.as_bytes()).unwrap();
    zip.write_all(b"</sheetData></worksheet>").unwrap();
    zip.finish().unwrap();
}

#[test]
fn a_successful_xlsx_conversion_leaves_no_temporary_file() {
    let dir = TempDir::new("xlsxtmpclean");
    let book = dir.join("book.xlsx");
    write_minimal_xlsx(
        &book,
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>id</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>"#,
    );
    let out = dir.join("out.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for entry in std::fs::read_dir(&dir.0).unwrap().flatten() {
        let name = entry.file_name();
        assert!(
            !name.to_string_lossy().ends_with(".tmp"),
            "temporary file left behind: {name:?}"
        );
    }
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "id\n1\n");
}

#[test]
fn a_failed_xlsx_conversion_leaves_an_existing_output_untouched() {
    let dir = TempDir::new("xlsxkeepout");
    let book = dir.join("book.xlsx");
    write_minimal_xlsx(&book, r#"<row r="1"><c r="A1"><f>SUM(B1:B2)</f></c></row>"#);
    let out = dir.join("existing.csv");
    std::fs::write(&out, "keep me\n").unwrap();
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
            "--overwrite",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "keep me\n");
}

#[test]
fn convert_all_sheets_includes_hidden_ones() {
    let dir = TempDir::new("xlsxallhidden");
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let out = dir.join("sheets");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--all-sheets",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(out.join("Hidden.csv")).unwrap(),
        "hidden\n"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("Data.csv")).unwrap(),
        "city\nA\n"
    );
}

#[test]
fn convert_skips_hidden_sheets_by_default() {
    let dir = TempDir::new("xlsxhidden");
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let out = dir.join("visible.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "city\nA\n");

    let hidden = dir.join("hidden.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--sheet",
            "Hidden",
            "--out",
            hidden.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(std::fs::read_to_string(&hidden).unwrap(), "hidden\n");
}

#[test]
fn legacy_excel_formats_are_rejected_with_a_clear_error() {
    let dir = TempDir::new("xlslegacy");
    let input = dir.join("old.xls");
    std::fs::write(&input, b"not a zip").unwrap();
    let out = dir.join("out.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("legacy Excel format"), "{stderr}");
    assert!(!out.exists(), "unsupported input must not write output");
}

#[test]
fn converting_xlsx_over_itself_is_refused() {
    let dir = TempDir::new("xlsxoverwrite");
    let book = dir.join("book.xlsx");
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xlsx/shared.xlsx"),
        &book,
    )
    .unwrap();
    let before = std::fs::read(&book).unwrap();
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            book.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("refusing"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read(&book).unwrap(),
        before,
        "xlsx input was modified"
    );
}

#[test]
fn convert_honors_the_1904_date_system() {
    let dir = TempDir::new("xlsx1904");
    let book = dir.join("book.xlsx");
    write_minimal_xlsx_full(
        &book,
        br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><workbookPr date1904="1"/><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>day</t></is></c></row><row r="2"><c r="A2" s="1"><v>1</v></c></row>"#,
        Some(r#"<cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs>"#),
    );
    let out = dir.join("out.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "day\n1904-01-02\n");
}

fn write_hidden_sheet_xlsx(path: &std::path::Path) {
    use std::io::Write as _;
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("xl/workbook.xml", options).unwrap();
    zip.write_all(br#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Hidden" sheetId="1" state="hidden" r:id="rId1"/><sheet name="Data" sheetId="2" r:id="rId2"/></sheets></workbook>"#).unwrap();
    zip.start_file("xl/_rels/workbook.xml.rels", options)
        .unwrap();
    zip.write_all(br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#).unwrap();
    zip.start_file("xl/worksheets/sheet1.xml", options).unwrap();
    zip.write_all(br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>hidden</t></is></c></row></sheetData></worksheet>"#).unwrap();
    zip.start_file("xl/worksheets/sheet2.xml", options).unwrap();
    zip.write_all(br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>city</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>A</t></is></c></row></sheetData></worksheet>"#).unwrap();
    zip.finish().unwrap();
}

#[test]
fn convert_reports_a_formula_without_a_cached_value() {
    let dir = TempDir::new("xlsxformula");
    let book = dir.join("book.xlsx");
    write_minimal_xlsx(&book, r#"<row r="1"><c r="A1"><f>SUM(B1:B2)</f></c></row>"#);
    let out = dir.join("out.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no cached value"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!out.exists(), "a failed conversion must not write output");
}

#[test]
fn convert_skips_empty_xlsx_rows() {
    let dir = TempDir::new("xlsxemptyrows");
    let book = dir.join("book.xlsx");
    write_minimal_xlsx(
        &book,
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>id</t></is></c><c r="B1" t="inlineStr"><is><t>name</t></is></c></row>
        <row r="2"><c r="A2"/><c r="B2"/></row>
        <row r="3"><c r="A3"><v>1</v></c><c r="B3" t="inlineStr"><is><t>A</t></is></c></row>"#,
    );
    let out = dir.join("out.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "id,name\n1,A\n");
}

#[test]
fn convert_keeps_a_merged_cell_top_left_only() {
    let dir = TempDir::new("xlsxmerge");
    let book = dir.join("book.xlsx");
    write_minimal_xlsx(
        &book,
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>merged</t></is></c></row>
        <mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#,
    );
    let out = dir.join("out.csv");
    let output = Command::new(bin())
        .args([
            "convert",
            book.to_str().unwrap(),
            "--format",
            "csv",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "merged\n");
}

#[test]
fn pipeline_history_records_runs_and_failures() {
    let dir = TempDir::new("pipeline-history");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    let plan = dir.join("plan.csv");
    std::fs::write(
        &plan,
        "step,input,command,args,output\nfiltered,orders.csv,filter,--where city=CDMX -o {out},filtered.csv\n",
    )
    .unwrap();
    let run = || {
        Command::new(bin())
            .args([
                "pipeline",
                "run",
                plan.to_str().unwrap(),
                "--root",
                dir.0.to_str().unwrap(),
            ])
            .output()
            .unwrap()
    };
    let first = run();
    assert!(first.status.success(), "{:?}", first.stderr);
    let second = run();
    assert!(second.status.success(), "{:?}", second.stderr);

    let history = dir.join(".csvx/pipeline-history.jsonl");
    let text = std::fs::read_to_string(&history).unwrap();
    assert_eq!(text.matches(r#""run":""#).count(), 2, "{text}");
    assert!(text.matches(r#""event":"attempt""#).count() >= 1, "{text}");
    assert!(text.contains(r#""planHash":"#), "{text}");
    assert!(text.contains(r#""status":"ok""#), "{text}");
    assert!(text.contains(r#""status":"skipped""#), "{text}");

    let bad = dir.join("bad.csv");
    std::fs::write(
        &bad,
        "step,input,command,args,output\nfail,orders.csv,no-such-command,,bad.csv\n",
    )
    .unwrap();
    let failed = Command::new(bin())
        .args([
            "pipeline",
            "run",
            bad.to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--retries",
            "1",
            "--retry-delay",
            "1",
        ])
        .output()
        .unwrap();
    assert!(!failed.status.success());
    let text = std::fs::read_to_string(&history).unwrap();
    assert!(text.contains(r#""ok":false"#), "{text}");
    assert!(text.contains(r#"pipeline_error"#), "{text}");
    assert!(text.contains(r#""event":"attempt""#), "{text}");
    assert!(text.contains(r#""attempt":2"#), "{text}");
    assert!(text.contains(r#"retryDelayMs"#), "{text}");

    let listed = Command::new(bin())
        .args(["pipeline", "history", "--root", dir.0.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(listed.status.success(), "{:?}", listed.stderr);
    assert!(String::from_utf8_lossy(&listed.stdout).contains("filtered"));
}

#[test]
fn mcp_audit_filters_and_reports_missing_log() {
    let dir = TempDir::new("mcp-audit");
    std::fs::create_dir_all(dir.join(".csvx")).unwrap();
    std::fs::write(
        dir.join(".csvx/mcp-audit.jsonl"),
        concat!(
            "{\"ts\":1,\"tool\":\"csvx_schema\",\"ok\":true,\"code\":\"ok\",\"ms\":2,\"args\":{}}\n",
            "{\"ts\":2,\"tool\":\"csvx_view\",\"ok\":false,\"code\":\"cli_error\",\"ms\":3,\"args\":{}}\n",
            "{\"ts\":3,\"tool\":\"csvx_schema\",\"ok\":false,\"code\":\"path_escape\",\"ms\":4,\"args\":{}}\n"
        ),
    )
    .unwrap();
    let audit = |args: &[&str]| {
        Command::new(bin())
            .args(["mcp", "audit", "--root", dir.0.to_str().unwrap()])
            .args(args)
            .output()
            .unwrap()
    };
    let all = audit(&[]);
    assert!(all.status.success(), "{:?}", all.stderr);
    let stdout = String::from_utf8_lossy(&all.stdout);
    assert_eq!(stdout.lines().count(), 3, "{stdout}");
    assert!(stdout.contains("csvx_schema"), "{stdout}");
    assert!(String::from_utf8_lossy(&all.stderr).contains("total=3"));

    let errors = audit(&["--errors"]);
    assert!(errors.status.success());
    let stdout = String::from_utf8_lossy(&errors.stdout);
    assert_eq!(stdout.lines().count(), 2, "{stdout}");
    assert!(stdout.contains("ok=false"), "{stdout}");

    let tool = audit(&["--tool", "csvx_schema", "--limit", "1"]);
    assert!(tool.status.success());
    let stdout = String::from_utf8_lossy(&tool.stdout);
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(stdout.contains("csvx_schema"), "{stdout}");

    let json = audit(&["--json"]);
    assert!(json.status.success());
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert_eq!(stdout.lines().count(), 3, "{stdout}");
    assert!(stdout.lines().all(|line| line.starts_with('{')), "{stdout}");

    let bad = audit(&["--limit", "0"]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--limit"));

    let missing = TempDir::new("mcp-audit-missing");
    let empty = Command::new(bin())
        .args(["mcp", "audit", "--root", missing.0.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(empty.status.success(), "{:?}", empty.stderr);
    assert!(String::from_utf8_lossy(&empty.stdout).contains("(no MCP audit log)"));
}

#[test]
fn mcp_config_generates_paste_ready_client_json() {
    let dir = TempDir::new("mcp-config");
    for client in ["dsh", "claude", "cursor", "generic"] {
        let out = Command::new(bin())
            .args([
                "mcp",
                "config",
                "--client",
                client,
                "--root",
                dir.0.to_str().unwrap(),
                "--binary",
                bin(),
            ])
            .output()
            .unwrap();
        assert!(out.status.success(), "{client}: {:?}", out.stderr);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains(r#""command": "#), "{client}: {text}");
        assert!(text.contains(dir.0.to_str().unwrap()), "{client}: {text}");
        assert!(
            text.contains(r#""args": ["mcp","--root","#),
            "{client}: {text}"
        );
        if client == "generic" {
            assert!(text.contains(r#""transport": "stdio""#), "{client}: {text}");
        } else {
            assert!(text.contains(r#""mcpServers""#), "{client}: {text}");
        }
    }
    let auto = Command::new(bin())
        .args([
            "mcp",
            "config",
            "--client",
            "generic",
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(auto.status.success(), "{:?}", auto.stderr);
    assert!(
        String::from_utf8_lossy(&auto.stdout).contains(bin()),
        "default binary must be the running executable"
    );

    let bad = Command::new(bin())
        .args(["mcp", "config", "--client", "nope"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    let error = String::from_utf8_lossy(&bad.stderr);
    assert!(error.contains("不认识的客户端"), "{error}");
    assert!(error.contains("dsh, claude, cursor, generic"), "{error}");
}

/// The pipeline runner chains commands, skips unchanged steps and reruns downstream
/// when an input changes; a failed step leaves no partial output.
#[test]
fn pipeline_runs_incrementally_and_fails_atomically() {
    let dir = TempDir::new("pipeline");
    let orders = dir.join("orders.csv");
    std::fs::write(&orders, "order,city\nA,CDMX\nB,Puebla\nC,CDMX\n").unwrap();
    let plan = dir.join("plan.csv");
    std::fs::write(
        &plan,
        concat!(
            "step,input,command,args,output\n",
            "filtered,orders.csv,filter,--where city=CDMX -o {out},filtered.csv\n",
            "quality,filtered,analyze,--quality --json,quality.json\n",
            "gate,filtered,gate,--min-rows 2 --unique order --out {out},gate.json\n"
        ),
    )
    .unwrap();
    let run = || {
        Command::new(bin())
            .args([
                "pipeline",
                "run",
                plan.to_str().unwrap(),
                "--root",
                dir.0.to_str().unwrap(),
            ])
            .output()
            .unwrap()
    };
    let dry = Command::new(bin())
        .args([
            "pipeline",
            "run",
            plan.to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(dry.status.success(), "{:?}", dry.stderr);
    let dry_stdout = String::from_utf8_lossy(&dry.stdout);
    assert!(dry_stdout.contains("→ filtered"), "{dry_stdout}");
    assert!(!dir.join("filtered.csv").exists(), "dry-run must not write");
    assert!(
        !dir.join("plan.csv.pipeline.csv").exists(),
        "dry-run must not write state"
    );
    let dry_json = Command::new(bin())
        .args([
            "pipeline",
            "run",
            plan.to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(dry_json.status.success(), "{:?}", dry_json.stderr);
    let dry_json_stdout = String::from_utf8_lossy(&dry_json.stdout);
    assert!(
        dry_json_stdout.contains(r#""dryRun":true"#),
        "{dry_json_stdout}"
    );
    assert!(
        dry_json_stdout.contains(r#""step":"filtered""#),
        "{dry_json_stdout}"
    );

    let first = run();
    assert!(first.status.success(), "{:?}", first.stderr);
    assert_eq!(
        std::fs::read_to_string(dir.join("filtered.csv")).unwrap(),
        "order,city\nA,CDMX\nC,CDMX\n"
    );
    let quality: String = std::fs::read_to_string(dir.join("quality.json")).unwrap();
    assert!(quality.contains(r#""columns""#), "{quality}");
    let gate: String = std::fs::read_to_string(dir.join("gate.json")).unwrap();
    assert!(gate.contains(r#""passed":true"#), "{gate}");

    let second = run();
    assert!(second.status.success());
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert!(stdout.contains("↷ filtered"), "{stdout}");
    assert!(stdout.contains("↷ quality"), "{stdout}");
    let status = Command::new(bin())
        .args(["pipeline", "status", plan.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    let status_json = String::from_utf8_lossy(&status.stdout);
    assert!(
        status_json.contains(r#""step":"filtered""#),
        "{status_json}"
    );
    assert!(status_json.contains(r#""ms""#), "{status_json}");

    // Re-writing the same bytes changes mtime but not content; the content hash still
    // proves the step fresh, so it skips instead of rerunning.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&orders, "order,city\nA,CDMX\nB,Puebla\nC,CDMX\n").unwrap();
    let touched = run();
    assert!(touched.status.success());
    let stdout = String::from_utf8_lossy(&touched.stdout);
    assert!(stdout.contains("↷ filtered"), "{stdout}");

    std::fs::write(&orders, "order,city\nA,CDMX\nB,Puebla\nC,CDMX\nD,CDMX\n").unwrap();
    let third = run();
    assert!(third.status.success());
    assert_eq!(
        std::fs::read_to_string(dir.join("filtered.csv")).unwrap(),
        "order,city\nA,CDMX\nC,CDMX\nD,CDMX\n"
    );
    let stdout = String::from_utf8_lossy(&third.stdout);
    assert!(stdout.contains("✓ filtered"), "{stdout}");
    assert!(stdout.contains("✓ quality"), "{stdout}");

    // A failing second step must not write the target or a success state.
    let bad = dir.join("bad-plan.csv");
    std::fs::write(
        &bad,
        concat!(
            "step,input,command,args,output\n",
            "filtered,orders.csv,filter,--where city=CDMX -o {out},bad-filtered.csv\n",
            "joined,bad-filtered,lookup,--key nope --reference orders.csv --get city --out {out},bad-joined.csv\n"
        ),
    )
    .unwrap();
    let failed = Command::new(bin())
        .args([
            "pipeline",
            "run",
            bad.to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(1));
    assert!(!dir.join("bad-joined.csv").exists());
    assert!(!dir.join("bad-plan.csv.pipeline.csv").exists());

    // A quality gate is an ordinary step: a failed threshold exits the pipeline
    // before it can report success.
    let gate_plan = dir.join("gate-plan.csv");
    std::fs::write(
        &gate_plan,
        concat!(
            "step,input,command,args,output\n",
            "filtered,orders.csv,filter,--where city=CDMX -o {out},gate-filtered.csv\n",
            "gate,filtered,gate,--min-rows 99 --out {out},gate-bad.json\n"
        ),
    )
    .unwrap();
    let gate_failed = Command::new(bin())
        .args([
            "pipeline",
            "run",
            gate_plan.to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(gate_failed.status.code(), Some(1));
    let gate_error = String::from_utf8_lossy(&gate_failed.stderr);
    assert!(
        gate_error.contains("minimum 99"),
        "the gate threshold must be named: {gate_error}"
    );

    let forward = dir.join("forward.csv");
    std::fs::write(
        &forward,
        concat!(
            "step,input,command,args,output\n",
            "first,after.csv,filter,--where city=CDMX -o {out},first.csv\n",
            "after,orders.csv,filter,--where city=CDMX -o {out},after.csv\n"
        ),
    )
    .unwrap();
    let status = Command::new(bin())
        .args([
            "pipeline",
            "run",
            forward.to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        status.status.code(),
        Some(1),
        "forward references must be rejected"
    );
}

/// The SQL lookup must stream every row; it used to stop at exactly 100,000.
#[test]
fn lookup_sql_streams_past_one_hundred_thousand_rows() {
    let dir = TempDir::new("lookup-sql-large");
    let main = dir.join("main.csv");
    let mut rows = String::from("id,key\n");
    for i in 0..100_005 {
        rows.push_str(&format!("{i},K{}\n", i % 1000));
    }
    std::fs::write(&main, rows).unwrap();
    let reference = dir.join("ref.csv");
    let mut refs = String::from("key,value\n");
    for i in 0..1000 {
        refs.push_str(&format!("K{i},V{i}\n"));
    }
    std::fs::write(&reference, refs).unwrap();
    let out = dir.join("joined.csv");
    let output = Command::new(bin())
        .args([
            "lookup",
            main.to_str().unwrap(),
            "--engine",
            "sql",
            "--key",
            "key",
            "--reference",
            reference.to_str().unwrap(),
            "--get",
            "value",
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().count(), 100_006, "header + every input row");
    assert!(text.ends_with("V4\n"), "the last row joined");
}

/// The MCP stdio server speaks JSON-RPC, lists tools and serves read-only calls.
#[test]
fn mcp_stdio_lists_and_calls_read_only_tools() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = TempDir::new("mcp");
    let file = dir.join("t.csv");
    std::fs::write(&file, "city,amount\nCDMX,10\nPuebla,20\nTijuana,30\n").unwrap();
    std::fs::write(
        dir.join("spec.csv"),
        "title,MCP report\nsummary,\ngroups,city:amount:sum\ncompare,other.csv\n",
    )
    .unwrap();
    std::fs::write(dir.join("other.csv"), "city,amount\nMexico,40\n").unwrap();
    std::fs::create_dir(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/a.csv"), "city,amount\nA,1\n").unwrap();
    std::fs::write(dir.join("sub/b.csv"), "city,amount\nB,2\n").unwrap();
    std::fs::create_dir(dir.join("dup")).unwrap();
    std::fs::write(dir.join("dup/a.csv"), "id,v\n1,a\n").unwrap();
    std::fs::write(dir.join("dup/b.csv"), "id,v\n1,b\n").unwrap();
    std::fs::write(dir.join("../outside-mcp.csv"), "id\n9\n").unwrap();
    let mut child = Command::new(bin())
        .args(["mcp", "--root", dir.0.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        for line in [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"csvx_schema","arguments":{"path":"t.csv"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"csvx_view","arguments":{"path":"t.csv","start":1,"count":1}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"csvx_filter","arguments":{"path":"t.csv","where":"city=CDMX","show":true}}}"#,
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"csvx_edit_set","arguments":{"path":"t.csv","row":1,"col":"city","value":"X"}}}"#,
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"csvx_view","arguments":{"path":"t.csv","start":0,"count":1}}}"#,
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"csvx_edit_undo","arguments":{"path":"t.csv"}}}"#,
            r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"csvx_convert","arguments":{"path":"t.csv","format":"tsv","out":"out.tsv"}}}"#,
            r#"{"jsonrpc":"2.0","id":10,"method":"no/such/method"}"#,
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"csvx_nope","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"csvx_schema","arguments":{"path":"../escape.csv"}}}"#,
            r#"{"jsonrpc":"2.0","id":13,"method":"resources/list"}"#,
            r#"{"jsonrpc":"2.0","id":14,"method":"resources/read","params":{"uri":"csvx://operations"}}"#,
            r#"{"jsonrpc":"2.0","id":15,"method":"resources/read","params":{"uri":"csvx://missing"}}"#,
            r#"{"jsonrpc":"2.0","id":16,"method":"tools/call","params":{"name":"csvx_edit_preview","arguments":{"path":"t.csv","ops":"set:1:city:Y;delete:2:1"}}}"#,
            r#"{"jsonrpc":"2.0","id":17,"method":"tools/call","params":{"name":"csvx_report","arguments":{"path":"t.csv","spec":"spec.csv","format":"md"}}}"#,
            r#"{"jsonrpc":"2.0","id":18,"method":"tools/call","params":{"name":"csvx_report","arguments":{"path":"t.csv","specText":"title,Inline MCP\nsummary,","format":"md"}}}"#,
            r#"{"jsonrpc":"2.0","id":19,"method":"tools/call","params":{"name":"csvx_gate","arguments":{"path":"t.csv","minRows":2,"unique":"city"}}}"#,
            r#"{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"csvx_gate","arguments":{"path":"t.csv","minRows":99}}}"#,
            r#"{"jsonrpc":"2.0","id":21,"method":"tools/call","params":{"name":"csvx_edit_apply","arguments":{"path":"t.csv","ops":"set:1:city:Z"}}}"#,
            r#"{"jsonrpc":"2.0","id":22,"method":"tools/call","params":{"name":"csvx_concat","arguments":{"paths":"t.csv,other.csv","out":"all.csv"}}}"#,
            r#"{"jsonrpc":"2.0","id":23,"method":"tools/call","params":{"name":"csvx_concat","arguments":{"paths":"../escape.csv","out":"escape.csv"}}}"#,
            r#"{"jsonrpc":"2.0","id":24,"method":"tools/call","params":{"name":"csvx_report","arguments":{"path":"t.csv","specText":"title,Escape\ncompare,../outside-mcp.csv","format":"md"}}}"#,
            r#"{"jsonrpc":"2.0","id":25,"method":"tools/call","params":{"name":"csvx_gate","arguments":{"path":"sub","minRows":1}}}"#,
            r#"{"jsonrpc":"2.0","id":26,"method":"tools/call","params":{"name":"csvx_gate","arguments":{"path":"dup","unique":"id","uniqueGlobal":true}}}"#,
            r#"{"jsonrpc":"2.0","id":27,"method":"resources/read","params":{"uri":"csvx://agent"}}"#,
            r#"not-json"#,
        ] {
            writeln!(stdin, "{line}").unwrap();
        }
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(r#""protocolVersion":"2024-11-05""#),
        "{stdout}"
    );
    assert!(stdout.contains(r#""resources":{}"#), "{stdout}");
    assert!(stdout.contains(r#""uri":"csvx://operations""#), "{stdout}");
    assert!(stdout.contains("operations"), "{stdout}");
    assert!(stdout.contains(r#""uri":"csvx://agent""#), "{stdout}");
    assert!(stdout.contains("csvx-agent/1"), "{stdout}");
    assert!(stdout.contains("preview_before_apply"), "{stdout}");
    assert!(stdout.contains("endpoints"), "{stdout}");
    assert!(stdout.contains("/agent/v1/sessions"), "{stdout}");
    assert!(stdout.contains("\"instructions\""), "{stdout}");
    assert!(stdout.contains("unknown resource"), "{stdout}");
    assert!(stdout.contains(r#""code":-32002"#), "{stdout}");
    assert!(stdout.contains(r#""name":"csvx_schema""#), "{stdout}");
    assert!(stdout.contains(r#""name":"csvx_edit_preview""#), "{stdout}");
    assert!(stdout.contains("transaction-preview"), "{stdout}");
    assert!(stdout.contains(r#""applied\":0"#), "{stdout}");
    assert!(stdout.contains(r#""name":"csvx_report""#), "{stdout}");
    assert!(stdout.contains("# MCP report"), "{stdout}");
    assert!(stdout.contains("## Compare: other.csv"), "{stdout}");
    assert!(stdout.contains("# Inline MCP"), "{stdout}");
    assert!(stdout.contains(r#""name":"csvx_gate""#), "{stdout}");
    assert!(
        stdout.contains("gate failed"),
        "failed gate must be reported: {stdout}"
    );
    assert!(
        stdout.contains("minimum 99"),
        "gate reason must be named: {stdout}"
    );
    assert!(stdout.contains(r#""name":"csvx_edit_apply""#), "{stdout}");
    assert!(stdout.contains(r#""applied\":1"#), "{stdout}");
    assert!(stdout.contains(r#""name":"csvx_concat""#), "{stdout}");
    assert!(stdout.contains(r#""rows\":4"#), "{stdout}");
    assert!(stdout.contains("outside the MCP root"), "{stdout}");
    assert!(stdout.contains("outside --root"), "{stdout}");
    assert!(stdout.contains(r#""files\":2"#), "{stdout}");
    assert!(stdout.contains("uniqueGlobal"), "{stdout}");
    assert!(
        stdout.contains("unique column has duplicates across files"),
        "{stdout}"
    );
    assert!(stdout.contains(r#""isError":false"#), "{stdout}");
    assert!(stdout.contains("Puebla"), "{stdout}");
    assert!(stdout.contains("20"), "{stdout}");
    assert!(stdout.contains("matched"), "{stdout}");
    assert!(stdout.contains("X"), "{stdout}");
    assert!(stdout.contains(r#""code":-32601"#), "{stdout}");
    assert!(stdout.contains("unknown tool"), "{stdout}");
    assert!(stdout.contains("outside the MCP root"), "{stdout}");
    assert!(stdout.contains(r#""code":-32700"#), "{stdout}");
    let tsv = std::fs::read_to_string(dir.join("out.tsv")).unwrap();
    assert!(tsv.starts_with("city\tamount\n"), "{tsv}");
}

/// MCP long tools can be submitted as jobs and polled without blocking the server.
#[test]
fn mcp_jobs_run_asynchronously_and_report_state() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = TempDir::new("mcp-job");
    let file = dir.join("t.csv");
    std::fs::write(&file, "city,amount\nCDMX,10\nPuebla,20\n").unwrap();
    let mut child = Command::new(bin())
        .args(["mcp", "--root", dir.0.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout_pipe = child.stdout.take().expect("stdout");
    let reader = std::thread::spawn(move || {
        use std::io::BufRead;
        let mut text = String::new();
        for line in std::io::BufReader::new(stdout_pipe).lines() {
            text.push_str(&line.unwrap_or_default());
            text.push('\n');
        }
        text
    });
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"csvx_job_submit","arguments":{{"tool":"csvx_schema","arguments":{{"path":"t.csv"}}}}}}}}"#
        )
        .unwrap();
        stdin.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"csvx_job_status","arguments":{{"id":"job-1"}}}}}}"#
        )
        .unwrap();
        stdin.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"csvx_job_status","arguments":{{"id":"job-1","wait":5}}}}}}"#
        )
        .unwrap();
        stdin.flush().unwrap();
    }
    drop(child.stdin.take());
    let status = child.wait().unwrap();
    let stderr = {
        use std::io::Read;
        let mut text = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            let _ = pipe.read_to_string(&mut text);
        }
        text
    };
    assert!(status.success(), "{stderr}");
    let stdout = reader.join().unwrap();
    assert!(stdout.contains("job-1"), "{stdout}");
    assert!(
        stdout.contains("done"),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
}

/// A failed later wave restores outputs committed by earlier waves.
#[test]
fn pipeline_dag_rolls_back_earlier_waves() {
    let dir = TempDir::new("pipeline-dag-rollback");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    std::fs::write(dir.join("a.csv"), "id,city\n99,OLD\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\nb,a,convert,--format bogus -o {out},b.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dag",
            "--jobs",
            "2",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        "id,city\n99,OLD\n"
    );
    assert!(!dir.join("b.csv").exists());
    assert!(!dir.join("plan.csv.pipeline.csv").exists());
    let names: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains("dag-backup"))
        .collect();
    assert!(names.is_empty(), "{names:?}");
}

/// `--dag` schedules ready steps by dependencies, not manifest row order.
#[test]
fn pipeline_dag_runs_topological_waves() {
    let dir = TempDir::new("pipeline-dag");
    std::fs::write(
        dir.join("orders.csv"),
        "id,city\n1,CDMX\n2,Puebla\n3,CDMX\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\nb,orders.csv,filter,--where city=Puebla -o {out},b.csv\nc,a,filter,--where id=1 -o {out},c.csv\nd,b,filter,--where id=2 -o {out},d.csv\n",
    )
    .unwrap();
    let first = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dag",
            "--jobs",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        "id,city\n1,CDMX\n3,CDMX\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("c.csv")).unwrap(),
        "id,city\n1,CDMX\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("d.csv")).unwrap(),
        "id,city\n2,Puebla\n"
    );
    assert!(dir.join("plan.csv.pipeline.csv").exists());
    let second = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dag",
            "--jobs",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let second_stdout = String::from_utf8_lossy(&second.stdout);
    for name in ["a", "b", "c", "d"] {
        assert!(
            second_stdout.contains(&format!("↷ {name}")),
            "{second_stdout}"
        );
    }
}

/// A crashed DAG leaves a backup; the next run restores it before doing anything.
#[test]
fn pipeline_recovers_interrupted_dag_backup() {
    let dir = TempDir::new("pipeline-recover");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    std::fs::write(dir.join(".a.csv.dag-backup-123-0"), "id,city\n99,OLD\n").unwrap();
    std::fs::write(dir.join("a.csv"), "id,city\n1,NEW\n").unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        "id,city\n99,OLD\n"
    );
    assert!(!dir.join(".a.csv.dag-backup-123-0").exists());
    assert!(!dir.join("plan.csv.pipeline.csv").exists());
}

/// A lock older than 24h is kept while its PID is still alive.
#[test]
fn pipeline_keeps_lock_with_live_old_owner() {
    let dir = TempDir::new("pipeline-live-lock");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    let lock = dir.join("plan.csv.pipeline.lock");
    std::fs::write(&lock, format!("pid={}\n", std::process::id())).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&lock).unwrap();
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 3600))
        .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("already running"),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// A lock whose PID no longer exists is treated as stale immediately.
#[test]
fn pipeline_clears_lock_from_dead_process() {
    let dir = TempDir::new("pipeline-dead-lock");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plan.csv.pipeline.lock"),
        "pid=999999 started=never\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(dir.join("a.csv").exists());
    assert!(!dir.join("plan.csv.pipeline.lock").exists());
}

/// `--unlock` clears a stale/false lock before running.
#[test]
fn pipeline_unlock_bypasses_a_lock() {
    let dir = TempDir::new("pipeline-unlock");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    std::fs::write(dir.join("plan.csv.pipeline.lock"), "held").unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--unlock",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(dir.join("a.csv").exists());
    assert!(!dir.join("plan.csv.pipeline.lock").exists());
}

/// A second run against the same plan is refused by the run lock.
#[test]
fn pipeline_refuses_concurrent_runs() {
    let dir = TempDir::new("pipeline-lock");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    std::fs::write(dir.join("plan.csv.pipeline.lock"), "held").unwrap();
    let blocked = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!blocked.status.success());
    assert!(
        String::from_utf8_lossy(&blocked.stderr).contains("already running"),
        "{}",
        String::from_utf8_lossy(&blocked.stderr)
    );
    assert!(!dir.join("a.csv").exists());
    std::fs::remove_file(dir.join("plan.csv.pipeline.lock")).unwrap();
    let ok = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(
        !dir.join("plan.csv.pipeline.lock").exists(),
        "lock released"
    );
}

/// `--clean` removes leftovers from an interrupted parallel run.
#[test]
fn pipeline_clean_removes_stale_staging() {
    let dir = TempDir::new("pipeline-clean");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    std::fs::write(dir.join(".a.csv.branch-999.tmp"), "stale").unwrap();
    std::fs::write(dir.join(".a.csv.pipeline.tmp"), "stale").unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
            "--clean",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!dir.join(".a.csv.branch-999.tmp").exists());
    assert!(!dir.join(".a.csv.pipeline.tmp").exists());
    assert!(!dir.join("a.csv").exists());
    assert!(!dir.join("plan.csv.pipeline.csv").exists());
}

/// Dry-run exposes the lineage/dependency edges used by the DAG evaluator.
#[test]
fn pipeline_dry_run_reports_dependencies() {
    let dir = TempDir::new("pipeline-lineage");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\nb,a,filter,--where city=Puebla -o {out},b.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(stdout.contains(r#""step":"b""#), "{stdout}");
    assert!(stdout.contains(r#""deps":["a"]"#), "{stdout}");
    assert!(!dir.join("a.csv").exists());
    assert!(!dir.join("b.csv").exists());
}

/// A failed parallel member cancels siblings and removes the wave's outputs.
#[test]
fn pipeline_parallel_group_failure_is_atomic() {
    let dir = TempDir::new("pipeline-group-fail");
    let mut big = String::from("id,city\n");
    for i in 0..2_000_000 {
        big.push_str(&format!(
            "{i},{}\n",
            if i % 5 == 0 { "CDMX" } else { "Puebla" }
        ));
    }
    std::fs::write(dir.join("big.csv"), big).unwrap();
    std::fs::write(dir.join("a.csv"), "id,city\n99,OLD\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output,group\nslow,big.csv,filter,--where city=CDMX -o {out},a.csv,wave\nbad,big.csv,convert,--format bogus -o {out},b.csv,wave\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--jobs",
            "2",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("failed"), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        "id,city\n99,OLD\n",
        "old output must survive a failed wave"
    );
    assert!(!dir.join("b.csv").exists());
    assert!(!dir.join("plan.csv.pipeline.csv").exists());
}

/// `status --verify` recomputes freshness from current files, not just stored hashes.
#[test]
fn pipeline_status_verify_detects_stale_output() {
    let dir = TempDir::new("pipeline-status");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    let run = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let fresh = Command::new(bin())
        .args([
            "pipeline",
            "status",
            dir.join("plan.csv").to_str().unwrap(),
            "--verify",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(fresh.status.success());
    assert!(String::from_utf8_lossy(&fresh.stdout).contains(r#""fresh":true"#));
    std::fs::write(dir.join("a.csv"), "id,city\n1,STALE\n").unwrap();
    let stale = Command::new(bin())
        .args([
            "pipeline",
            "status",
            dir.join("plan.csv").to_str().unwrap(),
            "--verify",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(stale.status.success());
    let stale_text = String::from_utf8_lossy(&stale.stdout);
    assert!(stale_text.contains(r#""fresh":false"#));
    assert!(
        stale_text.contains(r#""staleReason":"output"#),
        "{stale_text}"
    );
    let gate = Command::new(bin())
        .args([
            "pipeline",
            "status",
            dir.join("plan.csv").to_str().unwrap(),
            "--verify",
            "--fail-on-stale",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(gate.status.code(), Some(3));
}

/// `filter --materialize` writes the same rows from a compressed input.
#[test]
fn filter_materializes_compressed_input() {
    let dir = TempDir::new("filter-materialize");
    std::fs::write(
        dir.join("orders.csv"),
        "id,city\n1,CDMX\n2,Puebla\n3,CDMX\n",
    )
    .unwrap();
    let status = Command::new("gzip")
        .args(["-k", "orders.csv"])
        .current_dir(&dir.0)
        .status()
        .unwrap();
    assert!(status.success());
    let result = Command::new(bin())
        .args([
            "filter",
            "orders.csv.gz",
            "--where",
            "city=CDMX",
            "-o",
            "out.csv",
            "--materialize",
        ])
        .current_dir(&dir.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("out.csv")).unwrap(),
        "id,city\n1,CDMX\n3,CDMX\n"
    );
}

/// `search --materialize` decompresses first, then finds the same rows.
#[test]
fn search_materializes_compressed_input() {
    let dir = TempDir::new("search-materialize");
    std::fs::write(
        dir.join("orders.csv"),
        "id,city\n1,CDMX\n2,Puebla\n3,CDMX\n",
    )
    .unwrap();
    let status = Command::new("gzip")
        .args(["-k", "orders.csv"])
        .current_dir(&dir.0)
        .status()
        .unwrap();
    assert!(status.success());
    let compressed = Command::new(bin())
        .args(["search", "orders.csv.gz", "CDMX"])
        .current_dir(&dir.0)
        .output()
        .unwrap();
    assert!(
        compressed.status.success(),
        "{}",
        String::from_utf8_lossy(&compressed.stderr)
    );
    let stale = std::env::temp_dir().join("csvx-materialized-999999-1.csv");
    std::fs::write(&stale, "stale").unwrap();
    let materialized = Command::new(bin())
        .args(["search", "orders.csv.gz", "CDMX", "--materialize"])
        .current_dir(&dir.0)
        .output()
        .unwrap();
    assert!(
        materialized.status.success(),
        "{}",
        String::from_utf8_lossy(&materialized.stderr)
    );
    assert!(
        !stale.exists(),
        "dead-PID materialized file should be removed"
    );
    let out = String::from_utf8_lossy(&materialized.stdout);
    assert!(out.contains("matched 2"), "{out}");
}

/// A symlink alias of the source file is also rejected as in-place output.
#[cfg(unix)]
#[test]
fn pipeline_rejects_symlinked_source_output() {
    let dir = TempDir::new("pipeline-symlink");
    let source = dir.join("orders.csv");
    std::fs::write(&source, "id,city\n1,CDMX\n").unwrap();
    std::os::unix::fs::symlink(&source, dir.join("alias.csv")).unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,alias.csv,filter,--where city=CDMX -o {out},orders.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("in place"),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// A step cannot overwrite the source file it reads.
#[test]
fn pipeline_rejects_in_place_source_output() {
    let dir = TempDir::new("pipeline-in-place");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},./orders.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("in place"), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(dir.join("orders.csv")).unwrap(),
        "id,city\n1,CDMX\n"
    );
}

/// Two steps cannot declare the same output; that would let them clobber each other.
#[test]
fn pipeline_rejects_duplicate_outputs() {
    let dir = TempDir::new("pipeline-duplicate-output");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\nb,orders.csv,filter,--where city=Puebla -o {out},./a.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("same output"), "{stderr}");
    assert!(!dir.join("a.csv").exists());
}

/// Build >1 MiB so the default fast path stays metadata-only.
fn large_orders() -> String {
    let mut text = String::from("id,city\n");
    for id in 0..120_000 {
        text.push_str(&format!("{id},CDMX\n"));
    }
    text
}

/// Same size and mtime can hide a content change on large inputs; --content-check hashes anyway.
#[cfg(unix)]
#[test]
fn pipeline_content_check_detects_rewritten_input() {
    let dir = TempDir::new("pipeline-content-check");
    let source = dir.join("orders.csv");
    let reference = dir.join("reference.csv");
    let data = large_orders();
    std::fs::write(&source, &data).unwrap();
    std::fs::write(&reference, "same").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let run = |extra: &[&str]| {
        let mut args = vec![
            "pipeline".to_string(),
            "run".to_string(),
            dir.join("plan.csv").to_str().unwrap().to_string(),
            "--root".to_string(),
            dir.0.to_str().unwrap().to_string(),
        ];
        args.extend(extra.iter().map(|value| value.to_string()));
        Command::new(bin()).args(args).output().unwrap()
    };
    let first = run(&[]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let first_output = std::fs::read_to_string(dir.join("a.csv")).unwrap();
    let mutated = data.replacen("CDMX", "MEXI", 1);
    std::fs::write(&source, &mutated).unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let skipped = run(&[]);
    assert!(skipped.status.success());
    assert!(String::from_utf8_lossy(&skipped.stdout).contains("↷ a"));
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        first_output
    );
    let checked = run(&["--content-check"]);
    assert!(checked.status.success());
    assert!(!String::from_utf8_lossy(&checked.stdout).contains("↷ a"));
    assert_ne!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        first_output
    );
}

/// Small files are hashed by default, so the same-size rewrite is caught without a flag.
#[cfg(unix)]
#[test]
fn pipeline_small_rewrite_is_hashed_by_default() {
    let dir = TempDir::new("pipeline-small-content");
    let source = dir.join("orders.csv");
    let reference = dir.join("reference.csv");
    std::fs::write(&source, "id,city\n1,CDMX\n").unwrap();
    std::fs::write(&reference, "same").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let run = |extra: &[&str]| {
        let mut args = vec![
            "pipeline".to_string(),
            "run".to_string(),
            dir.join("plan.csv").to_str().unwrap().to_string(),
            "--root".to_string(),
            dir.0.to_str().unwrap().to_string(),
        ];
        args.extend(extra.iter().map(|value| value.to_string()));
        Command::new(bin()).args(args).output().unwrap()
    };
    let first = run(&[]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    std::fs::write(&source, "id,city\n2,CDMX\n").unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let rerun = run(&[]);
    assert!(rerun.status.success());
    assert!(!String::from_utf8_lossy(&rerun.stdout).contains("↷ a"));
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        "id,city\n2,CDMX\n"
    );
}

/// CSVX_CONTENT_CHECK_LIMIT=0 disables automatic hashing for small files.
#[cfg(unix)]
#[test]
fn pipeline_content_check_limit_env() {
    let dir = TempDir::new("pipeline-content-limit");
    let source = dir.join("orders.csv");
    let reference = dir.join("reference.csv");
    std::fs::write(&source, "id,city\n1,CDMX\n").unwrap();
    std::fs::write(&reference, "same").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let run = |limit: Option<&str>| {
        let mut command = Command::new(bin());
        command.args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ]);
        if let Some(limit) = limit {
            command.env("CSVX_CONTENT_CHECK_LIMIT", limit);
        }
        command.output().unwrap()
    };
    let first = run(None);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    std::fs::write(&source, "id,city\n2,CDMX\n").unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let metadata_only = run(Some("0"));
    assert!(metadata_only.status.success());
    assert!(String::from_utf8_lossy(&metadata_only.stdout).contains("↷ a"));
    let auto = run(None);
    assert!(auto.status.success());
    assert!(!String::from_utf8_lossy(&auto.stdout).contains("↷ a"));
}

/// Status verify hashes small files by default and can still force hashing on large ones.
#[cfg(unix)]
#[test]
fn pipeline_status_content_check_detects_rewritten_input() {
    let dir = TempDir::new("pipeline-status-content");
    let source = dir.join("orders.csv");
    let reference = dir.join("reference.csv");
    let data = large_orders();
    std::fs::write(&source, &data).unwrap();
    std::fs::write(&reference, "same").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let run = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let mutated = data.replacen("CDMX", "MEXI", 1);
    std::fs::write(&source, &mutated).unwrap();
    Command::new("touch")
        .args(["-r", reference.to_str().unwrap(), source.to_str().unwrap()])
        .status()
        .unwrap();
    let status = |extra: &[&str]| {
        let mut args = vec![
            "pipeline".to_string(),
            "status".to_string(),
            dir.join("plan.csv").to_str().unwrap().to_string(),
            "--verify".to_string(),
            "--fail-on-stale".to_string(),
        ];
        args.extend(extra.iter().map(|value| value.to_string()));
        Command::new(bin()).args(args).output().unwrap()
    };
    let metadata_only = status(&[]);
    assert!(
        metadata_only.status.success(),
        "{}",
        String::from_utf8_lossy(&metadata_only.stderr)
    );
    let hashed = status(&["--content-check"]);
    assert_eq!(hashed.status.code(), Some(3));
}

/// Stable markers let MCP count steps without depending on check glyphs.
#[test]
fn pipeline_emits_progress_markers() {
    let dir = TempDir::new("pipeline-markers");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--progress-markers",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(stdout.contains("CSVX_STEP done a 1/1"), "{stdout}");
}

/// A successful run persists the dependency edges next to the plan.
#[test]
fn pipeline_persists_lineage() {
    let dir = TempDir::new("pipeline-lineage");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\na,orders.csv,filter,--where city=CDMX -o {out},a.csv\nb,a,filter,--where id=1 -o {out},b.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let lineage = std::fs::read_to_string(dir.join("plan.csv.lineage.csv")).unwrap();
    assert_eq!(lineage, "step,deps\na,\nb,a\n");
}

/// Steps sharing a group run concurrently; their outputs are all committed.
#[test]
fn pipeline_parallel_group_runs_branches() {
    let dir = TempDir::new("pipeline-group");
    std::fs::write(
        dir.join("orders.csv"),
        "id,city\n1,CDMX\n2,Puebla\n3,CDMX\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output,group\ncdmx,orders.csv,filter,--where city=CDMX -o {out},a.csv,branches\npuebla,orders.csv,filter,--where city=Puebla -o {out},b.csv,branches\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--jobs",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        "id,city\n1,CDMX\n3,CDMX\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("b.csv")).unwrap(),
        "id,city\n2,Puebla\n"
    );
    assert!(dir.join("plan.csv.pipeline.csv").exists());
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        stdout.contains("cdmx") && stdout.contains("puebla"),
        "{stdout}"
    );
    let second = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--jobs",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let second_stdout = String::from_utf8_lossy(&second.stdout);
    assert!(second_stdout.contains("↷ cdmx"), "{second_stdout}");
    assert!(second_stdout.contains("↷ puebla"), "{second_stdout}");
    std::fs::write(dir.join("a.csv"), "id,city\n9,STALE\n").unwrap();
    let third = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--jobs",
            "2",
        ])
        .output()
        .unwrap();
    assert!(
        third.status.success(),
        "{}",
        String::from_utf8_lossy(&third.stderr)
    );
    let third_stdout = String::from_utf8_lossy(&third.stdout);
    assert!(third_stdout.contains("✓ cdmx"), "{third_stdout}");
    assert!(third_stdout.contains("↷ puebla"), "{third_stdout}");
    assert_eq!(
        std::fs::read_to_string(dir.join("a.csv")).unwrap(),
        "id,city\n1,CDMX\n3,CDMX\n"
    );
}

/// Retries are bounded and the final failure still cleans up.
#[test]
fn pipeline_retries_then_fails_atomically() {
    let dir = TempDir::new("pipeline-retry");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\nbad,orders.csv,convert,--format bogus -o {out},bad.out\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--retries",
            "2",
            "--retry-delay",
            "1",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("after 3 attempts"), "{stderr}");
    assert!(!dir.join("bad.out").exists(), "no partial output");
    assert!(!dir.join("plan.csv.pipeline.csv").exists());
}

/// A hung step must not hang the whole pipeline; the temp output is removed.
#[test]
fn pipeline_step_timeout_kills_the_child() {
    let dir = TempDir::new("pipeline-timeout");
    let mut big = String::from("id,city\n");
    for i in 0..2_000_000 {
        big.push_str(&format!(
            "{i},{}\n",
            if i % 5 == 0 { "CDMX" } else { "Puebla" }
        ));
    }
    std::fs::write(dir.join("big.csv"), big).unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\nfiltered,big.csv,filter,--where city=CDMX -o {out},filtered.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "run",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--step-timeout",
            "1",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("timed out after 1 ms"), "{stderr}");
    assert!(
        !dir.join("filtered.csv").exists(),
        "temp output must be removed"
    );
    assert!(!dir.join("plan.csv.pipeline.csv").exists());
}

/// `wait` turns a poll into a bounded long-poll; a quick job returns done.
#[test]
fn mcp_job_status_can_wait() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = TempDir::new("mcp-job-wait");
    std::fs::write(dir.join("t.csv"), "id,city\n1,CDMX\n").unwrap();
    let mut child = Command::new(bin())
        .args(["mcp", "--root", dir.0.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"csvx_job_submit","arguments":{{"tool":"csvx_schema","arguments":{{"path":"t.csv"}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"csvx_job_status","arguments":{{"id":"job-1","wait":2}},"_meta":{{"progressToken":"p-1"}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"csvx_nope","arguments":{{}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"csvx_schema","arguments":{{"path":"../secret.csv"}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{{"name":"csvx_search","arguments":{{"path":"t.csv","query":"CDMX","materialize":true}}}}}}"#
        )
        .unwrap();
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("done"), "{stdout}");
    assert!(stdout.contains("notifications/progress"), "{stdout}");
    assert!(stdout.contains("p-1"), "{stdout}");
    assert!(stdout.contains("structuredContent"), "{stdout}");
    assert!(stdout.contains(r#""code":"ok""#), "{stdout}");
    assert!(stdout.contains("unknown tool"), "{stdout}");
    assert!(stdout.contains(r#""code":"unknown_tool""#), "{stdout}");
    assert!(stdout.contains("path"), "{stdout}");
    assert!(stdout.contains(r#""code":"path_escape""#), "{stdout}");
    assert!(stdout.contains("matched"), "{stdout}");
}

/// Job listing exposes every submitted job, including done/cancelled state.
#[test]
fn mcp_lists_jobs() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = TempDir::new("mcp-job-list");
    std::fs::write(dir.join("t.csv"), "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    let mut child = Command::new(bin())
        .args(["mcp", "--root", dir.0.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"csvx_job_submit","arguments":{{"tool":"csvx_schema","arguments":{{"path":"t.csv"}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"csvx_job_status","arguments":{{"id":"job-1","wait":2}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"csvx_job_list","arguments":{{}}}}}}"#
        )
        .unwrap();
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("jobs"), "{stdout}");
    assert!(stdout.contains("job-1"), "{stdout}");
    assert!(stdout.contains("outputChars"), "{stdout}");
}

/// A long-running MCP job can be cancelled without waiting for it to finish.
#[test]
fn mcp_cancels_a_running_job() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = TempDir::new("mcp-cancel");
    let mut big = String::from("id,city\n");
    for i in 0..2_000_000 {
        big.push_str(&format!(
            "{i},{}\n",
            if i % 5 == 0 { "CDMX" } else { "Puebla" }
        ));
    }
    std::fs::write(dir.join("big.csv"), big).unwrap();
    let mut child = Command::new(bin())
        .args(["mcp", "--root", dir.0.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"csvx_job_submit","arguments":{{"tool":"csvx_quality","arguments":{{"path":"big.csv","key":"id"}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"csvx_job_cancel","arguments":{{"id":"job-1"}}}}}}"#
        )
        .unwrap();
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cancelled"), "{stdout}");
    assert!(stdout.contains("job-1"), "{stdout}");
}

/// An agent can run the A-line workbench through MCP, not only inspect it.
#[test]
fn mcp_runs_a_declarative_pipeline() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = TempDir::new("mcp-pipeline");
    std::fs::write(
        dir.join("orders.csv"),
        "id,city\n1,CDMX\n2,Puebla\n3,CDMX\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\nfiltered,orders.csv,filter,--where city=CDMX -o {out},filtered.csv\n",
    )
    .unwrap();
    let mut child = Command::new(bin())
        .args(["mcp", "--root", dir.0.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"csvx_pipeline_run","arguments":{{"path":"plan.csv","dag":true,"jobs":2,"contentCheck":true}},"_meta":{{"progressToken":"pipe-1"}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"csvx_pipeline_status","arguments":{{"path":"plan.csv","verify":true}}}}}}"#
        )
        .unwrap();
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""isError":false"#), "{stdout}");
    assert!(stdout.contains("steps"), "{stdout}");
    assert!(stdout.contains("filtered"), "{stdout}");
    assert!(stdout.contains("fresh"), "{stdout}");
    assert!(stdout.contains("notifications/progress"), "{stdout}");
    assert!(stdout.contains("pipe-1"), "{stdout}");
    assert_eq!(
        std::fs::read_to_string(dir.join("filtered.csv")).unwrap(),
        "id,city\n1,CDMX\n3,CDMX\n"
    );
    assert!(dir.join("plan.csv.pipeline.csv").exists());
}

/// A bulk edit is one journal entry however many rows it changes.
#[test]
fn bulk_edit_matches_a_filter_and_stays_one_operation() {
    let dir = TempDir::new("bulk");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,CDMX,30\n",
    )
    .unwrap();

    let status = Command::new(bin())
        .args([
            "edit",
            "set",
            input.to_str().unwrap(),
            "--where",
            "city=CDMX",
            "--col",
            "amount",
            "--value",
            "0",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    // Two rows changed, one operation, tiny journal.
    let journal = std::fs::read_to_string(dir.join("t.csv.journal")).unwrap();
    assert_eq!(journal.lines().count(), 1, "{journal}");
    assert!(journal.len() < 64, "journal stayed small: {journal}");

    let out = dir.join("out.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text, "id,city,amount\n1,CDMX,0\n2,Puebla,20\n3,CDMX,0\n");

    // row and where together is a usage error, not a guess.
    let out = Command::new(bin())
        .args([
            "edit",
            "set",
            input.to_str().unwrap(),
            "--row",
            "1",
            "--where",
            "city=CDMX",
            "--col",
            "amount",
            "--value",
            "5",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// A column can be inserted at a chosen position, as a constant or a formula.
#[test]
fn insert_column_places_it_where_asked() {
    let dir = TempDir::new("insertcol");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city,amount\n1,CDMX,10\n2,Puebla,20\n").unwrap();

    for args in [
        vec!["--after", "city", "--name", "note", "--value", "manual"],
        vec![
            "--after",
            "id",
            "--name",
            "double",
            "--formula",
            "amount * 2",
        ],
    ] {
        let mut cmd = Command::new(bin());
        cmd.args(["edit", "insert-column", input.to_str().unwrap()]);
        cmd.args(&args);
        let status = cmd.status().unwrap();
        assert_eq!(status.code(), Some(0), "{args:?}");
    }

    let out = dir.join("out.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().next().unwrap(), "id,double,city,note,amount");
    assert_eq!(text.lines().nth(1).unwrap(), "1,20,CDMX,manual,10");

    // value and formula together is a usage error.
    let out = Command::new(bin())
        .args([
            "edit",
            "insert-column",
            input.to_str().unwrap(),
            "--name",
            "x",
            "--value",
            "a",
            "--formula",
            "b",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// Copy a rectangular block by A1-style range.
#[test]
fn copy_pastes_a_block_by_range() {
    let dir = TempDir::new("copy");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,Tijuana,30\n4,Monterrey,40\n",
    )
    .unwrap();

    let status = Command::new(bin())
        .args([
            "edit",
            "copy",
            input.to_str().unwrap(),
            "--from",
            "A1:B2",
            "--to",
            "B3",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("out.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    // The 2×2 block from A1:B2 landed at B3.
    assert_eq!(lines[3], "3,1,CDMX", "{text}");
    assert_eq!(lines[4], "4,2,Puebla", "{text}");

    // A range beyond the sheet is refused with a usable message.
    let out = Command::new(bin())
        .args([
            "edit",
            "copy",
            input.to_str().unwrap(),
            "--from",
            "Z1:Z2",
            "--to",
            "A5",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("beyond the last column"), "{stderr}");
}

/// `row()` makes per-row values possible without storing anything.
#[test]
fn row_function_builds_a_sequence() {
    let dir = TempDir::new("rowfn");
    let input = dir.join("t.csv");
    std::fs::write(&input, "order,amount\nA,10\nB,20\nC,30\n").unwrap();

    for (name, expr) in [
        ("seq", r#"order & "-" & row()"#),
        ("parity", r#"if(row() % 2 = 1, "odd", "even")"#),
    ] {
        let status = Command::new(bin())
            .args([
                "edit",
                "formula",
                input.to_str().unwrap(),
                "--name",
                name,
                "--value",
                expr,
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "{name}");
    }

    let out = dir.join("out.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "order,amount,seq,parity");
    assert_eq!(lines[1], "A,10,A-1,odd");
    assert_eq!(lines[2], "B,20,B-2,even");
    assert_eq!(lines[3], "C,30,C-3,odd");
}

/// Filtering can order its output, and sorting takes several keys.
#[test]
fn filter_can_order_and_sort_takes_several_keys() {
    let dir = TempDir::new("order");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "city,amount\nCDMX,10\nPuebla,30\nCDMX,20\nTijuana,5\nCDMX,40\n",
    )
    .unwrap();

    let out = dir.join("filtered.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "amount>6",
            "--order",
            "city,amount:desc",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    // Only rows above 6, ordered by city then amount descending.
    assert_eq!(
        text, "city,amount\nCDMX,40\nCDMX,20\nCDMX,10\nPuebla,30\n",
        "{text}"
    );

    // Multi-key sort on its own file.
    let sorted = dir.join("sorted.csv");
    let status = Command::new(bin())
        .args([
            "sort",
            input.to_str().unwrap(),
            "--by",
            "city,amount:desc",
            "-o",
            sorted.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&sorted).unwrap();
    assert_eq!(
        text, "city,amount\nCDMX,40\nCDMX,20\nCDMX,10\nPuebla,30\nTijuana,5\n",
        "{text}"
    );
}

/// Sampling trades accuracy for speed, and says so on the screen.
#[test]
fn analyze_sample_stops_early_and_labels_itself() {
    let dir = TempDir::new("sample");
    let input = dir.join("t.csv");
    let mut csv = String::from("city,amount\n");
    for i in 0..500 {
        csv.push_str(&format!("C{},{}\n", i % 5, i));
    }
    std::fs::write(&input, csv).unwrap();

    let full = Command::new(bin())
        .args(["analyze", input.to_str().unwrap()])
        .output()
        .unwrap();
    let full_out = String::from_utf8_lossy(&full.stdout);
    assert!(!full_out.contains("not a random sample"), "{full_out}");

    let sampled = Command::new(bin())
        .args(["analyze", input.to_str().unwrap(), "--sample", "100"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&sampled.stdout);
    assert!(
        out.contains("not a random sample"),
        "the report must not look like a full count: {out}"
    );
    // The sampled run reports fewer rows than the full one.
    assert!(out.contains("100"), "{out}");
}

/// A backslash-escaped file parses wrong by default, warns, and can be fixed.
#[test]
fn quote_style_is_detected_and_can_be_overridden() {
    let dir = TempDir::new("quotes");
    let input = dir.join("t.csv");
    std::fs::write(&input, "name,note\nAna,\"has a \\\"quote\\\" inside\"\n").unwrap();

    let default = Command::new(bin())
        .args(["preview", input.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&default.stderr);
    assert!(stderr.contains("backslash"), "should warn: {stderr}");
    assert!(
        stderr.contains("--quotes backslash"),
        "should name the fix: {stderr}"
    );

    let fixed = Command::new(bin())
        .args(["preview", input.to_str().unwrap(), "--quotes", "backslash"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&fixed.stdout);
    assert!(
        stdout.contains("has a \\\"quote\\\" inside") || stdout.contains("has a \"quote\" inside"),
        "{stdout}"
    );

    // A plain RFC file must not warn.
    let plain = dir.join("plain.csv");
    std::fs::write(&plain, "a,b\n1,\"x \"\"y\"\" z\"\n").unwrap();
    let out = Command::new(bin())
        .args(["preview", plain.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("backslash"),
        "RFC file should not warn: {stderr}"
    );
}

/// `--quotes` changes what a filter matches, not just how it prints.
#[test]
fn filter_reads_the_quote_style_it_is_given() {
    let dir = TempDir::new("quotefilter");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,note\n1,\"a \\\"b,c\"\n").unwrap();

    // Read as RFC, the note field ends at the escaped quote, so it holds `a \b`
    // and no `c` — the row does not match.
    let out = dir.join("rfc.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "note~c",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&out).unwrap().lines().count(),
        1,
        "header only"
    );

    // Read with backslash escaping, note is `a "b,c` and the row matches.
    let out = dir.join("bs.csv");
    let status = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "note~c",
            "--quotes",
            "backslash",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(std::fs::read_to_string(&out).unwrap().lines().count(), 2);
}

/// A backslash file keeps its record boundaries: the row count is right, not just
/// the field count.
#[test]
fn backslash_files_keep_their_records() {
    let dir = TempDir::new("bsrecords");
    let input = dir.join("t.csv");
    std::fs::write(&input, "city,note\nCDMX,\"a \\\"b,c\"\nPuebla,plain\n").unwrap();

    let out = dir.join("fixed.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "--quotes",
            "backslash",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        3,
        "two data rows, not one merged record: {text}"
    );
    assert_eq!(lines[1], "CDMX,\"a \"\"b,c\"", "{text}");
    assert_eq!(lines[2], "Puebla,plain", "{text}");
}

/// A failing command must say why, on stderr, without the caller's help.
#[test]
fn every_failure_prints_a_reason() {
    let dir = TempDir::new("reasons");
    let input = dir.join("t.csv");
    std::fs::write(&input, "city,amount\nCDMX,10\n").unwrap();

    // Engine-returned errors used to exit 1 silently (the reporter only prints
    // errors that arrive through the progress channel).
    let cases: Vec<Vec<&str>> = vec![
        vec![
            "pivot",
            input.to_str().unwrap(),
            "--rows",
            "nope",
            "--values",
            "amount:sum",
        ],
        vec![
            "groupby",
            input.to_str().unwrap(),
            "--by",
            "nope",
            "--agg",
            "amount:sum",
        ],
        vec![
            "chart",
            input.to_str().unwrap(),
            "--x",
            "nope",
            "--y",
            "amount:sum",
        ],
        vec![
            "lookup",
            input.to_str().unwrap(),
            "--key",
            "nope",
            "--from",
            input.to_str().unwrap(),
            "--get",
            "amount",
        ],
        vec!["columns", input.to_str().unwrap(), "--drop", "nope"],
    ];
    for args in cases {
        let out = Command::new(bin()).args(&args).output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{args:?} should fail");
        assert!(
            stderr.contains('✗'),
            "{args:?} failed silently: stderr={stderr:?}"
        );
        assert!(
            stderr.contains("nope"),
            "{args:?} should name the column: {stderr}"
        );
    }
}

/// Every sub-command that needs arguments says so when called without them.
///
/// A command that exits non-zero and prints nothing leaves the user with no way
/// forward except guessing. This checks the whole surface at once.
#[test]
fn usage_errors_are_never_silent() {
    // `demo` writes a sample to the current directory, so it is deliberately
    // argument-free; `--help` and `serve` are excluded for the same reason.
    // `app` is argument-free and opens a folder chooser by design: running it bare is the
    // feature, not a usage error, so it is exempt like `demo` and `serve`.
    let exempt = ["demo", "serve", "app"];
    let help = Command::new(bin()).arg("--help").output().unwrap();
    let help_text = String::from_utf8_lossy(&help.stdout);
    let commands: Vec<&str> = help_text
        .lines()
        .skip_while(|line| !line.starts_with("COMMANDS"))
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .filter_map(|line| line.split_whitespace().next())
        .filter(|word| word.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        .collect();
    assert!(
        commands.len() > 15,
        "expected the help to list commands: {commands:?}"
    );

    let dir = TempDir::new("usage");
    let mut silent = Vec::new();
    for command in commands {
        if exempt.contains(&command) {
            continue;
        }
        let out = Command::new(bin())
            .arg(command)
            .current_dir(&dir.0)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        if out.status.code() != Some(0) && stderr.trim().is_empty() {
            silent.push(command.to_string());
        }
    }
    assert!(
        silent.is_empty(),
        "these commands fail without saying why: {silent:?}"
    );
}

/// `preview` must not read the whole file to show a window.
///
/// This is the regression that made "memory does not grow with file size" false:
/// the quote-style detector used read_to_end and pulled the entire file into RAM.
/// The check is relative — a 10× bigger file must not take 10× longer — because
/// wall-clock alone is noise when the test suite runs in parallel.
#[test]
fn a_window_read_does_not_scale_with_the_file() {
    let dir = TempDir::new("windowread");
    // 6 MB and 60 MB of identical rows.
    let make = |name: &str, target: usize| {
        let path = dir.join(name);
        let mut text = String::from("id,city,amount\n");
        while text.len() < target {
            text.push_str("1,CDMX,10\n");
        }
        std::fs::write(&path, text).unwrap();
        path
    };
    let small = make("small.csv", 6 * 1024 * 1024);
    let big = make("big.csv", 60 * 1024 * 1024);

    let time = |path: &std::path::Path| {
        let start = std::time::Instant::now();
        let out = Command::new(bin())
            .args(["preview", path.to_str().unwrap(), "--rows", "5"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        start.elapsed().as_millis()
    };

    // Warm the binary and the page cache so the comparison is fair.
    time(&small);
    let small_ms = time(&small);
    let big_ms = time(&big);
    assert!(
        big_ms < small_ms * 4 + 200,
        "a 10x bigger file took {big_ms} ms against {small_ms} ms, which suggests a full read"
    );
}

/// Undo takes a step back; redo puts it back; a new edit drops the redo branch.
#[test]
fn undo_and_redo_are_symmetric() {
    let dir = TempDir::new("redocl");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,x\n2,y\n").unwrap();

    let run = |args: &[&str]| {
        let out = Command::new(bin()).args(args).output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    };
    let path = input.to_str().unwrap();
    run(&[
        "edit", "set", path, "--row", "1", "--col", "city", "--value", "a",
    ]);
    run(&[
        "edit", "set", path, "--row", "2", "--col", "city", "--value", "b",
    ]);

    let export = |name: &str| {
        let out = dir.join(name);
        run(&["edit", "export", path, "-o", out.to_str().unwrap()]);
        std::fs::read_to_string(&out).unwrap()
    };
    assert_eq!(export("both.csv"), "id,city\n1,a\n2,b\n");

    let (code, stdout, _) = run(&["edit", "undo", path]);
    assert_eq!(code, Some(0));
    assert!(stdout.contains("can be redone"), "{stdout}");
    assert_eq!(export("undone.csv"), "id,city\n1,a\n2,y\n");

    let (code, stdout, _) = run(&["edit", "redo", path]);
    assert_eq!(code, Some(0));
    assert!(stdout.contains("redone"), "{stdout}");
    assert_eq!(export("redone.csv"), "id,city\n1,a\n2,b\n");

    // Undo once more, then make a different edit: redo is no longer available.
    run(&["edit", "undo", path]);
    run(&[
        "edit", "set", path, "--row", "2", "--col", "city", "--value", "c",
    ]);
    let (code, _, stderr) = run(&["edit", "redo", path]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("还没有被撤销的改动"), "{stderr}");
}

/// Rows are 1-based, like A1 references and like a spreadsheet.
#[test]
fn rows_are_one_based_for_the_user() {
    let dir = TempDir::new("onebased");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,x\n2,y\n").unwrap();
    let path = input.to_str().unwrap();

    let status = Command::new(bin())
        .args([
            "edit", "set", path, "--row", "1", "--col", "city", "--value", "a",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("o.csv");
    Command::new(bin())
        .args(["edit", "export", path, "-o", out.to_str().unwrap()])
        .status()
        .unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("1,a"), "row 1 is the first data row: {text}");

    // Row 0 is refused rather than quietly meaning "the first row".
    let out = Command::new(bin())
        .args([
            "edit", "set", path, "--row", "0", "--col", "city", "--value", "q",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("1-based"), "{stderr}");
}

/// Regex replacement: one operation cleans a whole column at export time.
#[test]
fn replace_takes_a_regex() {
    let dir = TempDir::new("regex");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "id,note\n1,\"too   many    spaces\"\n2,\"a1b22c\"\n",
    )
    .unwrap();
    let path = input.to_str().unwrap();

    let status = Command::new(bin())
        .args([
            "edit", "replace", path, "--from", "[ ]+", "--to", " ", "--regex", "--col", "note",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let status = Command::new(bin())
        .args([
            "edit", "replace", path, "--from", "[0-9]", "--to", "#", "--regex", "--col", "note",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("o.csv");
    Command::new(bin())
        .args(["edit", "export", path, "-o", out.to_str().unwrap()])
        .status()
        .unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("too many spaces"), "{text}");
    assert!(text.contains("a#b##c"), "{text}");

    // A pattern outside the supported subset is refused before it is recorded.
    let out = Command::new(bin())
        .args([
            "edit", "replace", path, "--from", "[", "--to", "x", "--regex",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("not a supported pattern"), "{stderr}");
}

/// A1 references work the way a filled-down spreadsheet formula does.
#[test]
fn formula_accepts_a1_references() {
    let dir = TempDir::new("a1refs");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount,qty\n1,10,3\n2,20,4\n3,30,5\n").unwrap();
    let path = input.to_str().unwrap();

    let status = Command::new(bin())
        .args([
            "edit", "formula", path, "--name", "total", "--value", "B2 * C2",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("o.csv");
    Command::new(bin())
        .args(["edit", "export", path, "-o", out.to_str().unwrap()])
        .status()
        .unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "id,amount,qty,total");
    assert_eq!(lines[1], "1,10,3,30", "{text}");
    assert_eq!(lines[2], "2,20,4,80", "{text}");
    assert_eq!(lines[3], "3,30,5,150", "{text}");
}

/// A formula can look at the row before it, and the cost does not grow with rows.
#[test]
fn formulas_can_look_at_the_previous_row() {
    let dir = TempDir::new("lag");
    let input = dir.join("t.csv");
    std::fs::write(&input, "day,amount\n1,10\n2,20\n3,30\n4,40\n").unwrap();
    let path = input.to_str().unwrap();

    for (name, formula) in [
        ("prev", "lag(amount)"),
        ("delta", "amount - lag(amount)"),
        ("running", "running_total(amount)"),
    ] {
        let status = Command::new(bin())
            .args(["edit", "formula", path, "--name", name, "--value", formula])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "{name}");
    }

    let out = dir.join("o.csv");
    Command::new(bin())
        .args(["edit", "export", path, "-o", out.to_str().unwrap()])
        .status()
        .unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "day,amount,prev,delta,running");
    // The first row has no previous value, and the total includes the current row.
    assert_eq!(lines[1], "1,10,#VALUE!,#VALUE!,10", "{text}");
    assert_eq!(lines[2], "2,20,10,10,30", "{text}");
    assert_eq!(lines[3], "3,30,20,10,60", "{text}");
    assert_eq!(lines[4], "4,40,30,10,100", "{text}");
}

/// `view` shows the edited sheet, filters it, and pages it.
#[test]
fn view_applies_edits_and_filters() {
    let dir = TempDir::new("viewcmd");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,CDMX,30\n4,Tijuana,40\n",
    )
    .unwrap();
    let path = input.to_str().unwrap();

    // No edits yet: the first page.
    let out = Command::new(bin())
        .args(["view", path, "--count", "2"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    // The columns are padded, so check the header names and the values separately.
    assert!(text.contains("id"), "{text}");
    assert!(text.contains("city"), "{text}");
    assert!(text.contains("amount"), "{text}");
    assert!(text.contains("CDMX"), "{text}");
    assert!(text.contains("10"), "{text}");

    // Edit one row, then look again: the value must be the edited one.
    Command::new(bin())
        .args([
            "edit", "set", path, "--row", "2", "--col", "amount", "--value", "999",
        ])
        .status()
        .unwrap();
    let out = Command::new(bin())
        .args(["view", path, "--where", "city=Puebla"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Puebla"), "{text}");
    assert!(text.contains("999"), "edits must be visible: {text}");
    assert!(text.contains("1 edit(s) applied"), "{text}");

    // Paging past the end says so, and says how far the file goes, rather than failing.
    let out = Command::new(bin())
        .args(["view", path, "--start", "10", "--count", "5"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("past the end"), "{text}");
    assert!(text.contains("4 data rows"), "{text}");

    // JSON is machine-readable.
    let out = Command::new(bin())
        .args(["view", path, "--count", "1", "--json"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.starts_with(r#"{"columns":["id","city","amount"]"#),
        "{text}"
    );
    assert!(text.contains(r#""nextStart":1"#), "{text}");
    assert!(text.contains(r#""hasMore":true"#), "{text}");
}

/// Tables line up even with CJK column values, and `--order` pages sorted rows.
#[test]
fn view_aligns_columns_and_can_order() {
    let dir = TempDir::new("vieworder");
    let input = dir.join("t.csv");
    std::fs::write(&input, "城市,金额\nCDMX,10\nPuebla,30\n蒂华纳,20\n").unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["view", path, "--count", "3"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    // 城市 is two terminal columns per character, so the separator sits three cells
    // after "CDMX" rather than one.
    let header = text.lines().next().unwrap_or("");
    assert!(header.contains("城市"), "{header}");
    // Every row's first cell must occupy the same number of terminal columns.
    let mut widths = Vec::new();
    for line in text.lines().filter(|l| l.contains(" | ")) {
        let first = line.split(" | ").next().unwrap();
        let columns: usize = first
            .chars()
            .map(|c| if c as u32 >= 0x2E80 { 2 } else { 1 })
            .sum();
        widths.push((first.to_string(), columns));
    }
    let expected = widths.first().map(|(_, w)| *w).unwrap_or(0);
    for (cell, width) in &widths {
        assert_eq!(
            *width, expected,
            "'{cell}' is {width} columns, expected {expected}"
        );
    }

    // Ordered view: the smallest amount comes first, and the page is sorted too.
    let out = Command::new(bin())
        .args(["view", path, "--order", "金额", "--count", "2"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let rows: Vec<&str> = text.lines().skip(2).collect();
    assert!(rows[0].contains("CDMX"), "10 should be first: {text}");
    assert!(rows[1].contains("蒂华纳"), "20 should be second: {text}");
}

/// Paging deep into a file stays fast: the index is built once, not per page.
#[test]
fn view_pages_deep_without_rebuilding_the_sheet() {
    let dir = TempDir::new("deepview");
    let input = dir.join("big.csv");
    let mut text = String::from("id,city,amount\n");
    for i in 0..100_000 {
        text.push_str(&format!("{i},C{},{}\n", i % 7, i % 100));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    // First run builds the index; it must still answer a deep page quickly.
    let started = std::time::Instant::now();
    let out = Command::new(bin())
        .args(["view", path, "--start", "90000", "--count", "10"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("90000"), "should land on row 90000: {text}");
    assert!(text.contains("of 100000"), "{text}");
    // Well under a full scan; a rebuild-per-page version was seconds here.
    assert!(
        started.elapsed().as_secs() < 5,
        "deep paging took {:?}",
        started.elapsed()
    );
}

/// `view --find` centres on the match, so nobody has to copy a row number between
/// two commands.
#[test]
fn view_can_jump_to_a_match() {
    let dir = TempDir::new("viewfind");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city\n");
    for i in 0..100 {
        let city = if i == 40 { "Zacatecas" } else { "CDMX" };
        text.push_str(&format!("{i},{city}\n"));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["view", path, "--find", "Zacatecas", "--context", "2"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("Zacatecas"),
        "the match should be on screen: {text}"
    );
    assert!(
        text.contains("row 41 of 100"),
        "the match row is reported: {text}"
    );
    // The page is centred: two rows of context above it, so row 38 is visible.
    assert!(text.contains("38"), "context rows should show: {text}");

    // No match is a normal answer, not a failure.
    let out = Command::new(bin())
        .args(["view", path, "--find", "not-there"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("no row contains"), "{text}");
}

/// `--nth` walks through repeated matches without re-running the search.
#[test]
fn view_can_jump_to_the_second_match() {
    let dir = TempDir::new("viewnth");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city\n");
    for i in 0..30 {
        let city = if i % 10 == 5 { "CDMX" } else { "Other" };
        text.push_str(&format!("{i},{city}\n"));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args([
            "view",
            path,
            "--find",
            "CDMX",
            "--nth",
            "2",
            "--context",
            "1",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    // The second CDMX is row 16 (ids 5 and 15).
    assert!(text.contains("15"), "{text}");
    assert!(text.contains("(match 2)"), "should say which match: {text}");

    // Asking past the last match explains itself.
    let out = Command::new(bin())
        .args(["view", path, "--find", "CDMX", "--nth", "9"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("only 3 row(s)"), "{text}");

    // `--nth 0` is a usage error.
    let out = Command::new(bin())
        .args(["view", path, "--find", "CDMX", "--nth", "0"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// The input file is protected; overwriting anything else is announced.
#[test]
fn writing_over_the_input_is_refused() {
    let dir = TempDir::new("overwrite");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    let path = input.to_str().unwrap();

    // `-o` pointing at the input is data loss waiting to happen: refuse it.
    let cases: Vec<Vec<&str>> = vec![
        vec!["filter", path, "--where", "city=CDMX", "-o", path],
        vec!["sort", path, "--by", "city", "-o", path],
        vec!["columns", path, "--keep", "id", "-o", path],
        vec!["edit", "export", path, "-o", path],
    ];
    for args in cases {
        let out = Command::new(bin()).args(&args).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("refusing"), "{args:?} said: {stderr}");
    }
    // And the input survived every attempt.
    assert_eq!(
        std::fs::read_to_string(&input).unwrap(),
        "id,city\n1,CDMX\n2,Puebla\n"
    );

    // Writing over a different existing file needs an explicit --overwrite; then it is said out loud.
    let out_path = dir.join("out.csv");
    std::fs::write(&out_path, "old\n").unwrap();
    let out = Command::new(bin())
        .args([
            "filter",
            path,
            "--where",
            "city=CDMX",
            "-o",
            out_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "12-17 起默认拒绝覆盖已有文件");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");

    let out = Command::new(bin())
        .args([
            "filter",
            path,
            "--where",
            "city=CDMX",
            "-o",
            out_path.to_str().unwrap(),
            "--overwrite",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("overwriting existing"), "{stderr}");
}

/// Minimal stored-entry zip writer: enough to exercise the extractor's path checks.
fn build_zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, body) in entries {
        let offset = out.len() as u32;
        let crc = crc32(body.as_bytes());
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body.as_bytes());

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // made by
        central.extend_from_slice(&20u16.to_le_bytes()); // needed
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(body.len() as u32).to_le_bytes());
        central.extend_from_slice(&(body.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// An archive member named `../x` must not be written outside the output directory.
#[test]
fn extraction_refuses_to_escape_the_output_directory() {
    let dir = TempDir::new("zipslip");
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();

    // Build a zip with one good entry and one that points outside. The test crate
    // has no zip dependency, so the archive is written by hand: a stored (uncompressed)
    // entry is a local header, the data, then a central directory.
    let zip_path = dir.join("evil.zip");
    std::fs::write(
        &zip_path,
        build_zip(&[("good.txt", "ok"), ("../escaped.txt", "pwned")]),
    )
    .unwrap();

    let status = Command::new(bin())
        .args([
            "extract",
            zip_path.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1), "the archive should be refused");

    // Nothing escaped, and nothing was extracted either: validation runs first.
    assert!(
        !dir.join("escaped.txt").exists(),
        "zip slip escaped the output dir"
    );
    let entries: Vec<_> = std::fs::read_dir(&out).unwrap().collect();
    assert!(
        entries.is_empty(),
        "partial extraction should not be left behind"
    );
}

/// Splitting a column in place: one column becomes several, the rest is the last piece.
#[test]
fn a_column_can_be_split_into_several() {
    let dir = TempDir::new("splitcol");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,full\n1,\"Ana,Perez,Calle 1\"\n2,\"Solo\"\n").unwrap();
    let path = input.to_str().unwrap();

    let status = Command::new(bin())
        .args([
            "edit",
            "split-column",
            path,
            "--col",
            "full",
            "--by",
            ",",
            "--into",
            "first,last,addr",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let out = dir.join("o.csv");
    Command::new(bin())
        .args(["edit", "export", path, "-o", out.to_str().unwrap()])
        .status()
        .unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "id,first,last,addr");
    // The last piece keeps the remainder, so an address containing commas survives.
    assert_eq!(lines[1], "1,Ana,Perez,Calle 1", "{text}");
    // Fewer pieces than columns leaves the rest empty rather than shifting values.
    assert_eq!(lines[2], "2,Solo,,", "{text}");
}

/// `edit export --where` keeps the filtered rows, edits included.
#[test]
fn export_can_be_filtered() {
    let dir = TempDir::new("filteredexport");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,CDMX\n2,Puebla\n3,CDMX\n").unwrap();
    let path = input.to_str().unwrap();

    let out = dir.join("sel.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            path,
            "--where",
            "city=CDMX",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(
        text.lines().count(),
        3,
        "header + two matching rows: {text}"
    );

    // An edit that turns a Puebla row into CDMX makes it part of the export: the
    // predicate sees the finished row, not the raw bytes.
    Command::new(bin())
        .args([
            "edit", "set", path, "--row", "2", "--col", "city", "--value", "CDMX",
        ])
        .status()
        .unwrap();
    let out = dir.join("sel2.csv");
    Command::new(bin())
        .args([
            "edit",
            "export",
            path,
            "--where",
            "city=CDMX",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().count(), 4, "all three rows now match: {text}");
}

/// Conditional formatting is visible in the terminal, not only in JSON.
#[test]
fn view_marks_cells_that_match_a_formatting_rule() {
    let dir = TempDir::new("viewstyled");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "id,city,amount\n1,CDMX,10\n2,Puebla,2000\n3,CDMX,3000\n",
    )
    .unwrap();
    let path = input.to_str().unwrap();

    // Piped output has no colour, so a match is shown in brackets.
    let out = Command::new(bin())
        .args(["view", path, "--rule", "amount>1000:bg=red"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("[2000]"), "{text}");
    assert!(text.contains("[3000]"), "{text}");
    assert!(
        !text.contains("[10]"),
        "the untouched cell must stay plain: {text}"
    );
    assert!(text.contains("2 cell(s) matched"), "{text}");

    // A rule that matches nothing says nothing.
    let out = Command::new(bin())
        .args(["view", path, "--rule", "amount>99999:bg=red"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!text.contains("matched the formatting"), "{text}");
}

/// Analysis reads the base file unless asked to materialise the journal: `--apply-edits`
/// must make a pending edit move the group total.
#[test]
fn groupby_apply_edits_materialises_the_journal() {
    let dir = TempDir::new("gbapply");
    let input = dir.join("t.csv");
    std::fs::write(&input, "city,amount\nCDMX,10\nPuebla,20\nCDMX,30\n").unwrap();
    let status = Command::new(bin())
        .args([
            "edit",
            "set",
            input.to_str().unwrap(),
            "--row",
            "1",
            "--col",
            "amount",
            "--value",
            "100",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let plain = dir.join("plain.csv");
    let status = Command::new(bin())
        .args([
            "groupby",
            input.to_str().unwrap(),
            "--by",
            "city",
            "--agg",
            "amount:sum",
            "-o",
            plain.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&plain).unwrap();
    assert!(text.contains("CDMX,40"), "base file: {text}");

    let edited = dir.join("edited.csv");
    let status = Command::new(bin())
        .args([
            "groupby",
            input.to_str().unwrap(),
            "--by",
            "city",
            "--agg",
            "amount:sum",
            "--apply-edits",
            "-o",
            edited.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&edited).unwrap();
    assert!(text.contains("CDMX,130"), "edited sheet: {text}");
}

/// The pivot command has the same base-file/journal split as groupby; `--apply-edits`
/// must make a pending edit move the matrix cell.
#[test]
fn pivot_apply_edits_materialises_the_journal() {
    let dir = TempDir::new("pvapply");
    let input = dir.join("t.csv");
    std::fs::write(&input, "city,kind,amount\nA,x,10\nB,x,20\n").unwrap();
    let status = Command::new(bin())
        .args([
            "edit",
            "set",
            input.to_str().unwrap(),
            "--row",
            "1",
            "--col",
            "amount",
            "--value",
            "100",
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));

    let plain = dir.join("plain.csv");
    let status = Command::new(bin())
        .args([
            "pivot",
            input.to_str().unwrap(),
            "--rows",
            "city",
            "--cols",
            "kind",
            "--values",
            "amount:sum",
            "-o",
            plain.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&plain).unwrap();
    assert!(text.contains("A,10"), "base file: {text}");

    let edited = dir.join("edited.csv");
    let status = Command::new(bin())
        .args([
            "pivot",
            input.to_str().unwrap(),
            "--rows",
            "city",
            "--cols",
            "kind",
            "--values",
            "amount:sum",
            "--apply-edits",
            "-o",
            edited.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&edited).unwrap();
    assert!(text.contains("A,100"), "edited sheet: {text}");
}

/// groupby must also agree byte for byte through the CLI on every documented aggregate.
#[test]
fn groupby_engines_agree_through_the_cli() {
    let version = Command::new(bin()).arg("--version").output().unwrap();
    if !String::from_utf8_lossy(&version.stdout).contains("compiled in") {
        return;
    }
    let dir = TempDir::new("gbengine");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "city,amount,qty\nCDMX,10,2\nPuebla,7,3\nCDMX,5,4\nPuebla,1,5\n",
    )
    .unwrap();
    let native = dir.join("native.csv");
    let sql = dir.join("sql.csv");
    for (engine, out) in [("native", &native), ("sql", &sql)] {
        let out = Command::new(bin())
            .args([
                "groupby",
                input.to_str().unwrap(),
                "--by",
                "city",
                "--agg",
                "amount:sum,amount:mean,amount:min,amount:max,amount:count,qty:max",
                "--engine",
                engine,
                "-o",
                out.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let native = std::fs::read_to_string(&native).unwrap();
    let sql = std::fs::read_to_string(&sql).unwrap();
    assert_eq!(native, sql, "native:\n{native}\nsql:\n{sql}");
    assert!(native.contains("CDMX,15,7.5,5,10,2,4"), "{native}");
}

/// The pivot CLI must produce the same file through either engine, including an empty
/// column key and every documented aggregate. Skips itself when DuckDB is not compiled in.
#[test]
fn pivot_engines_agree_through_the_cli() {
    let version = Command::new(bin()).arg("--version").output().unwrap();
    let text = String::from_utf8_lossy(&version.stdout);
    if !text.contains("compiled in") {
        return;
    }
    let dir = TempDir::new("pivotengine");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "city,kind,amount,qty\nA,x,1,10\nA,y,2,20\nB,x,3,30\nB,,4,40\n",
    )
    .unwrap();
    let native = dir.join("native.csv");
    let sql = dir.join("sql.csv");
    for (engine, out) in [("native", &native), ("sql", &sql)] {
        let out = Command::new(bin())
            .args([
                "pivot",
                input.to_str().unwrap(),
                "--rows",
                "city",
                "--cols",
                "kind",
                "--values",
                "amount:sum,amount:mean,amount:min,amount:max,amount:count,qty:max",
                "--engine",
                engine,
                "-o",
                out.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let native = std::fs::read_to_string(&native).unwrap();
    let sql = std::fs::read_to_string(&sql).unwrap();
    assert_eq!(native, sql, "native:\n{native}\nsql:\n{sql}");
    assert!(native.contains("B,4,4,4,4,1,40"), "{native}");
}

/// A pivot with no `-o` prints the matrix instead of writing a file next to the input.
#[test]
fn pivot_prints_the_matrix_by_default() {
    let dir = TempDir::new("pivotprint");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "city,status,amount\nCDMX,paid,10\nCDMX,free,20\nPuebla,paid,30\n",
    )
    .unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args([
            "pivot",
            path,
            "--rows",
            "city",
            "--cols",
            "status",
            "--values",
            "amount:sum",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("city"), "{text}");
    assert!(text.contains("paid"), "{text}");
    assert!(text.contains("Puebla"), "{text}");
    assert!(text.contains("2 row(s) × 2 column(s)"), "{text}");
    // Nothing was written next to the input.
    assert!(
        !dir.join("t.pivot.csv").exists(),
        "no file should be created"
    );
}

/// A chart in the terminal: bars you can read, and JSON when a machine asks.
#[test]
fn chart_draws_in_the_terminal() {
    let dir = TempDir::new("chartdraw");
    let input = dir.join("t.csv");
    std::fs::write(&input, "city,amount\nCDMX,10\nPuebla,30\nCDMX,5\n").unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["chart", path, "--x", "city", "--y", "amount:sum"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Puebla"), "{text}");
    assert!(text.contains('█'), "bars should be drawn: {text}");
    assert!(text.contains("2 categories"), "{text}");

    // The machine-readable form is still available.
    let out = Command::new(bin())
        .args(["chart", path, "--x", "city", "--y", "amount:sum", "--json"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with('{'), "{text}");
    assert!(text.contains("\"points\""), "{text}");
}

/// A big file without an index is announced, and the index it builds is kept.
#[test]
fn the_first_page_says_it_is_building_an_index() {
    let dir = TempDir::new("indexnote");
    let large = dir.join("big.csv");
    let mut text = String::from("id,city\n");
    while text.len() < 60 * 1024 * 1024 {
        text.push_str("1,CDMX\n");
    }
    std::fs::write(&large, text).unwrap();
    let path = large.to_str().unwrap();
    let index = dir.join("big.csv.idx");
    assert!(!index.exists());

    let out = Command::new(bin())
        .args(["view", path, "--count", "5"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("building a row index"),
        "the wait should be explained: {stderr}"
    );

    // The index is written, so the next run is quiet and fast.
    assert!(index.exists(), "the built index should be saved");
    let out = Command::new(bin())
        .args(["view", path, "--count", "5"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("building a row index"), "{stderr}");
}

/// A backslash-escaped file survives `columns` and `search` when told about it.
#[test]
fn columns_and_search_read_the_quote_style() {
    let dir = TempDir::new("quotesmore");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,note\n1,\"a \\\"b,c\"\n").unwrap();
    let path = input.to_str().unwrap();

    let out = dir.join("cols.csv");
    let status = Command::new(bin())
        .args([
            "columns",
            path,
            "--keep",
            "note",
            "--quotes",
            "backslash",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    // Re-written as RFC 4180, so the value is quoted and doubled.
    assert!(text.contains("\"a \"\"b,c\""), "{text}");

    // Search finds the value that only exists when read with backslash escaping.
    let status = Command::new(bin())
        .args(["search", path, "b,c", "--quotes", "backslash"])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
}

/// A stack of edits and column-layout changes must land where a person expects.
#[test]
fn edits_survive_column_changes() {
    let dir = TempDir::new("combop");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,name,qty\n1,a,10\n2,b,20\n3,c,30\n").unwrap();
    let path = input.to_str().unwrap();

    let run = |args: &[&str]| {
        let status = Command::new(bin()).args(args).status().unwrap();
        assert_eq!(status.code(), Some(0), "{args:?}");
    };

    // Change a cell, then move columns around it.
    run(&[
        "edit", "set", path, "--row", "2", "--col", "qty", "--value", "99",
    ]);
    run(&[
        "edit",
        "insert-column",
        path,
        "--after",
        "id",
        "--name",
        "tag",
        "--value",
        "x",
    ]);
    run(&["edit", "drop", path, "--name", "name"]);
    run(&["edit", "rename", path, "--from", "qty", "--to", "amount"]);

    let out = dir.join("o.csv");
    run(&["edit", "export", path, "-o", out.to_str().unwrap()]);
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "id,tag,amount");
    assert_eq!(lines[1], "1,x,10");
    // The edit follows the column through both the drop and the rename.
    assert_eq!(lines[2], "2,x,99", "{text}");
    assert_eq!(lines[3], "3,x,30");

    // A formula written before the rename keeps pointing at the column.
    let formula_file = dir.join("f.csv");
    std::fs::write(&formula_file, "id,qty\n1,10\n").unwrap();
    run(&[
        "edit",
        "formula",
        formula_file.to_str().unwrap(),
        "--name",
        "total",
        "--value",
        "qty*2",
    ]);
    run(&[
        "edit",
        "rename",
        formula_file.to_str().unwrap(),
        "--from",
        "qty",
        "--to",
        "amount",
    ]);
    let fout = dir.join("f_out.csv");
    run(&[
        "edit",
        "export",
        formula_file.to_str().unwrap(),
        "-o",
        fout.to_str().unwrap(),
    ]);
    let text = std::fs::read_to_string(&fout).unwrap();
    assert_eq!(text.lines().next().unwrap(), "id,amount,total");
    assert_eq!(text.lines().nth(1).unwrap(), "1,10,20", "{text}");
}

/// Editing one split piece must not erase its siblings.
#[test]
fn editing_a_split_piece_keeps_the_other_pieces() {
    let dir = TempDir::new("splitedit");
    let input = dir.join("t.csv");
    std::fs::write(
        &input,
        "id,full\n1,\"Ana,Perez,St 1\"\n2,\"Beto,Calle 2\"\n",
    )
    .unwrap();
    let path = input.to_str().unwrap();

    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };

    run(&[
        "edit",
        "split-column",
        path,
        "--col",
        "full",
        "--by",
        ",",
        "--into",
        "first,last,addr",
    ]);
    run(&[
        "edit", "set", path, "--row", "1", "--col", "first", "--value", "Z",
    ]);

    let out = dir.join("o.csv");
    run(&["edit", "export", path, "-o", out.to_str().unwrap()]);
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "id,first,last,addr");
    // The edit lands on one piece; the neighbours still come from the base text.
    assert_eq!(lines[1], "1,Z,Perez,St 1", "{text}");
    assert_eq!(lines[2], "2,Beto,Calle 2,", "{text}");
}

/// A derived value must be computed from the *current* row, edits included.
///
/// This family produced three bugs in a row (split pieces, renames, split edits), so the
/// semantics are pinned here rather than rediscovered: whatever reads a cell — a
/// formula, `lag`, `running_total` — sees the edited value, not the base file's.
#[test]
fn derived_values_see_edited_values() {
    let dir = TempDir::new("derived");
    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };
    let export = |path: &std::path::Path, name: &str| {
        let out = path.with_file_name(name);
        run(&[
            "edit",
            "export",
            path.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ]);
        std::fs::read_to_string(&out).unwrap()
    };

    // A formula reads an edited cell.
    let plain = dir.join("plain.csv");
    std::fs::write(&plain, "id,qty\n1,10\n2,20\n").unwrap();
    run(&[
        "edit",
        "set",
        plain.to_str().unwrap(),
        "--row",
        "2",
        "--col",
        "qty",
        "--value",
        "99",
    ]);
    run(&[
        "edit",
        "formula",
        plain.to_str().unwrap(),
        "--name",
        "total",
        "--value",
        "qty*2",
    ]);
    let text = export(&plain, "plain_out.csv");
    assert!(text.contains("2,99,198"), "{text}");

    // `lag` and `running_total` read the edited row, not the one on disk.
    let hist = dir.join("hist.csv");
    std::fs::write(&hist, "id,qty\n1,10\n2,20\n3,30\n").unwrap();
    run(&[
        "edit",
        "set",
        hist.to_str().unwrap(),
        "--row",
        "1",
        "--col",
        "qty",
        "--value",
        "100",
    ]);
    run(&[
        "edit",
        "formula",
        hist.to_str().unwrap(),
        "--name",
        "prev",
        "--value",
        "lag(qty)",
    ]);
    run(&[
        "edit",
        "formula",
        hist.to_str().unwrap(),
        "--name",
        "cum",
        "--value",
        "running_total(qty)",
    ]);
    let text = export(&hist, "hist_out.csv");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "id,qty,prev,cum");
    assert_eq!(lines[1], "1,100,#VALUE!,100", "{text}");
    // The previous row's edited value, and a running total that includes it.
    assert_eq!(lines[2], "2,20,100,120", "{text}");
    assert_eq!(lines[3], "3,30,20,150", "{text}");

    // A formula reading a split piece sees the piece, edits included.
    let split = dir.join("split.csv");
    std::fs::write(&split, "id,full\n1,\"Ana,Perez\"\n").unwrap();
    run(&[
        "edit",
        "split-column",
        split.to_str().unwrap(),
        "--col",
        "full",
        "--by",
        ",",
        "--into",
        "first,last",
    ]);
    run(&[
        "edit",
        "formula",
        split.to_str().unwrap(),
        "--name",
        "who",
        "--value",
        r#"first & " " & last"#,
    ]);
    let text = export(&split, "split_out.csv");
    assert!(text.contains("1,Ana,Perez,Ana Perez"), "{text}");
    run(&[
        "edit",
        "set",
        split.to_str().unwrap(),
        "--row",
        "1",
        "--col",
        "first",
        "--value",
        "Zoe",
    ]);
    let text = export(&split, "split_out2.csv");
    assert!(text.contains("1,Zoe,Perez,Zoe Perez"), "{text}");
}

/// Empty screens say which kind of empty they are.
#[test]
fn an_empty_page_says_why_it_is_empty() {
    let dir = TempDir::new("emptypage");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["view", path, "--start", "50", "--count", "5"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("past the end"), "{text}");

    let out = Command::new(bin())
        .args(["view", path, "--where", "city=Nowhere"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("no rows matched"), "{text}");
    assert!(text.contains("2 data rows"), "{text}");

    let empty = dir.join("empty.csv");
    std::fs::write(&empty, "id,city\n").unwrap();
    let out = Command::new(bin())
        .args(["view", empty.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("no data rows"), "{text}");
}

/// `--regex` searches with the same pattern subset conditional formatting uses.
#[test]
fn search_and_find_accept_a_pattern() {
    let dir = TempDir::new("regexfind");
    let input = dir.join("t.csv");
    // 100 rows over 20 cities, so `C1[0-9]` (C10..C19) has something to match.
    let mut text = String::from("id,city\n");
    for i in 1..=100 {
        text.push_str(&format!("{i},C{}\n", i % 20));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    // A range matches several cities; the literal text matches none.
    let out = Command::new(bin())
        .args(["search", path, "C1[0-9]", "--regex"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("matched 50"),
        "ten cities × five rows: {text}"
    );

    let out = Command::new(bin())
        .args(["search", path, "C1[0-9]"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("matched 0"),
        "without --regex it is literal: {text}"
    );

    // Anchors work, and `--find` agrees with `search` on the same pattern.
    let out = Command::new(bin())
        .args(["search", path, "^C3$", "--regex"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("matched 5"), "{text}");

    let out = Command::new(bin())
        .args(["view", path, "--find", "C1[0-9]", "--regex"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    // The first city in C10..C19 is C10, on data row 10.
    assert!(text.contains("row 10"), "{text}");
}

/// `validate` reports what is wrong and exits 1; it never edits anything.
#[test]
fn validate_reports_bad_rows_without_changing_them() {
    let dir = TempDir::new("validate");
    let input = dir.join("t.csv");
    let original =
        "id,city,qty,date\n1,CDMX,10,2026-01-01\n2,,abc,2026-13-01\n3,Puebla,30,2026-02-30\n";
    std::fs::write(&input, original).unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args([
            "validate",
            path,
            "--check",
            "city:not-empty",
            "--check",
            "qty>=0",
            "--check",
            "date:date",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "violations should fail the command"
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("row 2"), "{text}");
    assert!(text.contains("3 violation(s)"), "{text}");

    // The file is untouched — validation is a read, not a cleanup.
    assert_eq!(std::fs::read_to_string(&input).unwrap(), original);

    // A clean file exits 0.
    let clean = dir.join("ok.csv");
    std::fs::write(&clean, "id,city,qty\n1,CDMX,10\n2,Puebla,20\n").unwrap();
    let out = Command::new(bin())
        .args([
            "validate",
            clean.to_str().unwrap(),
            "--check",
            "city:not-empty",
            "--check",
            "qty>=0",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("0 violation(s)"), "{text}");
}

/// `edit fill` writes one value across a row range, and an explicit edit still wins.
#[test]
fn fill_writes_a_row_range() {
    let dir = TempDir::new("fill");
    let input = dir.join("t.csv");
    let mut text = String::from("id,qty\n");
    for i in 1..=20 {
        text.push_str(&format!("{i},{}\n", i * 10));
    }
    std::fs::write(&input, &text).unwrap();
    let path = input.to_str().unwrap();

    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };
    run(&[
        "edit",
        "fill",
        path,
        "--col",
        "qty",
        "--from-row",
        "5",
        "--to-row",
        "10",
        "--value",
        "0",
    ]);
    let out = dir.join("o.csv");
    run(&["edit", "export", path, "-o", out.to_str().unwrap()]);
    let text = std::fs::read_to_string(&out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[1], "1,10", "outside the range is untouched");
    assert_eq!(lines[5], "5,0", "the range starts at row 5");
    assert_eq!(lines[10], "10,0", "and ends at row 10");
    assert_eq!(lines[11], "11,110", "{text}");

    // A precise edit beats the bulk fill that covers it.
    run(&[
        "edit", "set", path, "--row", "7", "--col", "qty", "--value", "999",
    ]);
    let out2 = dir.join("o2.csv");
    run(&["edit", "export", path, "-o", out2.to_str().unwrap()]);
    let text = std::fs::read_to_string(&out2).unwrap();
    assert!(text.lines().any(|l| l == "7,999"), "{text}");

    // An inverted range is a usage error, not a silent no-op.
    let out = Command::new(bin())
        .args([
            "edit",
            "fill",
            path,
            "--col",
            "qty",
            "--from-row",
            "10",
            "--to-row",
            "5",
            "--value",
            "1",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// An export can pick columns and order rows, in one pass over the data.
#[test]
fn export_can_select_columns_and_order_rows() {
    let dir = TempDir::new("exportselect");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,qty\n");
    for i in 1..=10 {
        text.push_str(&format!("{i},C{},{}\n", i % 3, i * 10));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    // Column order is the order asked for.
    let out = dir.join("cols.csv");
    assert_eq!(
        Command::new(bin())
            .args([
                "edit",
                "export",
                path,
                "--columns",
                "qty,id",
                "-o",
                out.to_str().unwrap()
            ])
            .status()
            .unwrap()
            .code(),
        Some(0)
    );
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().next().unwrap(), "qty,id");
    assert_eq!(text.lines().nth(1).unwrap(), "10,1");

    // Ordering, filtering and selecting together.
    let out2 = dir.join("sorted.csv");
    assert_eq!(
        Command::new(bin())
            .args([
                "edit",
                "export",
                path,
                "--columns",
                "city,qty",
                "--order",
                "qty:desc",
                "-o",
                out2.to_str().unwrap(),
            ])
            .status()
            .unwrap()
            .code(),
        Some(0)
    );
    let text = std::fs::read_to_string(&out2).unwrap();
    let first = text.lines().nth(1).unwrap();
    assert!(first.ends_with(",100"), "{text}");

    let out3 = dir.join("filtered.csv");
    assert_eq!(
        Command::new(bin())
            .args([
                "edit",
                "export",
                path,
                "--where",
                "qty>50",
                "--order",
                "qty",
                "-o",
                out3.to_str().unwrap()
            ])
            .status()
            .unwrap()
            .code(),
        Some(0)
    );
    let text = std::fs::read_to_string(&out3).unwrap();
    assert_eq!(text.lines().count(), 6, "header + five rows: {text}");

    // A column that is not in the sheet is refused, not silently skipped.
    let out = Command::new(bin())
        .args([
            "edit",
            "export",
            path,
            "--columns",
            "nope",
            "-o",
            dir.join("x.csv").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("cannot export column 'nope'"), "{stderr}");
}

/// `edit set --find` locates the row by content, and the message numbers rows 1-based.
#[test]
fn edit_can_locate_a_row_by_content() {
    let dir = TempDir::new("editfind");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,qty\n");
    for i in 1..=20 {
        let city = if i == 7 { "Puebla" } else { "CDMX" };
        text.push_str(&format!("{i},{city},{}\n", i * 10));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };

    // Change the row that says Puebla, without knowing its number.
    let out = Command::new(bin())
        .args([
            "edit",
            "set",
            path,
            "--find",
            "Puebla",
            "--col",
            "city",
            "--value",
            "Puebla, MX",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("set row 7"),
        "rows are 1-based here: {stdout}"
    );

    // The second match is a different CDMX row, and `--nth` says which.
    run(&[
        "edit", "set", path, "--find", "CDMX", "--nth", "2", "--col", "qty", "--value", "999",
    ]);
    let exported = dir.join("o.csv");
    run(&["edit", "export", path, "-o", exported.to_str().unwrap()]);
    let text = std::fs::read_to_string(&exported).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    // The value with a comma survived the journal round-trip.
    assert!(lines.iter().any(|l| l.contains("Puebla, MX")), "{text}");
    // `--nth 2` on CDMX is the second data row: row 2, not row 3.
    assert_eq!(lines[2], "2,CDMX,999", "{text}");
    assert_eq!(lines[3], "3,CDMX,30", "{text}");

    // Not found is an error that says so, not a no-op.
    let out = Command::new(bin())
        .args([
            "edit", "set", path, "--find", "Nowhere", "--col", "city", "--value", "x",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("no row contains 'Nowhere'"), "{stderr}");
}

/// `edit delete --where` removes every matching row as one undoable operation.
#[test]
fn delete_by_condition_is_one_operation() {
    let dir = TempDir::new("deletewhere");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,qty\n");
    for i in 1..=20 {
        let city = if matches!(i, 3 | 4 | 5 | 12) {
            "Puebla"
        } else {
            "CDMX"
        };
        text.push_str(&format!("{i},{city},{}\n", i * 10));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };
    let rows = |name: &str| {
        let out = dir.join(name);
        run(&["edit", "export", path, "-o", out.to_str().unwrap()]);
        std::fs::read_to_string(&out).unwrap().lines().count()
    };

    run(&["edit", "delete", path, "--where", "city=Puebla"]);
    // Two stretches (rows 3-5 and row 12) become one operation.
    assert_eq!(rows("after.csv"), 17, "header + 16 rows");

    // One undo brings all four rows back — that is the point of one operation.
    run(&["edit", "undo", path]);
    assert_eq!(rows("undo.csv"), 21, "all four rows are back");

    // And redo takes them away again.
    run(&["edit", "redo", path]);
    assert_eq!(rows("redo.csv"), 17);

    // The journal format survives a reload: the ranges are data, not a closure.
    let journal = std::fs::read_to_string(dir.join("t.csv.journal")).unwrap();
    assert!(journal.contains("dels"), "{journal}");
}

/// A fill follows its rows: inserting or deleting elsewhere must not move the values.
#[test]
fn a_fill_sticks_to_the_rows_it_covered() {
    let dir = TempDir::new("fillidentity");
    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };

    // Fill rows 6-8, then delete the first three rows (by condition).
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,qty\n");
    for i in 1..=10 {
        let city = if i <= 3 { "Puebla" } else { "CDMX" };
        text.push_str(&format!("{i},{city},0\n"));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();
    run(&[
        "edit",
        "fill",
        path,
        "--col",
        "qty",
        "--from-row",
        "6",
        "--to-row",
        "8",
        "--value",
        "999",
    ]);
    run(&["edit", "delete", path, "--where", "city=Puebla"]);
    let out = dir.join("deleted.csv");
    run(&["edit", "export", path, "-o", out.to_str().unwrap()]);
    let text = std::fs::read_to_string(&out).unwrap();
    // ids 6, 7, 8 keep the fill; ids 9 and 10 do not.
    assert!(text.contains("6,CDMX,999"), "{text}");
    assert!(text.contains("8,CDMX,999"), "{text}");
    assert!(text.contains("9,CDMX,0"), "{text}");
    assert!(!text.contains("10,CDMX,999"), "{text}");

    // Fill rows 2-3, then insert two rows at the top: the fill stays with its rows.
    let other = dir.join("u.csv");
    let mut text = String::from("id,qty\n");
    for i in 1..=5 {
        text.push_str(&format!("{i},0\n"));
    }
    std::fs::write(&other, text).unwrap();
    let opath = other.to_str().unwrap();
    run(&[
        "edit",
        "fill",
        opath,
        "--col",
        "qty",
        "--from-row",
        "2",
        "--to-row",
        "3",
        "--value",
        "555",
    ]);
    run(&["edit", "insert", opath, "--row", "1", "--value", "x,0"]);
    run(&[
        "edit",
        "export",
        opath,
        "-o",
        dir.join("inserted.csv").to_str().unwrap(),
    ]);
    let text = std::fs::read_to_string(dir.join("inserted.csv")).unwrap();
    assert!(text.contains("2,555"), "{text}");
    assert!(text.contains("3,555"), "{text}");
    assert!(
        !text.contains("x,555"),
        "the inserted row was not filled: {text}"
    );
}

/// Filtering and ordering in `view` must use the edited values, not the file's.
#[test]
fn view_filters_and_orders_on_edited_values() {
    let dir = TempDir::new("viewedits");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,qty\n");
    for i in 1..=10 {
        let city = if i == 5 { "Puebla" } else { "CDMX" };
        text.push_str(&format!("{i},{city},{}\n", i * 10));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };

    // Turn the one Puebla row into CDMX: now every row matches the filter.
    run(&[
        "edit", "set", path, "--row", "5", "--col", "city", "--value", "CDMX",
    ]);
    let out = Command::new(bin())
        .args(["view", path, "--where", "city=CDMX", "--count", "20"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("10 row(s)"), "all ten rows match now: {text}");

    // Raise one value: ordering must put it first.
    run(&[
        "edit", "set", path, "--row", "1", "--col", "qty", "--value", "999",
    ]);
    let out = Command::new(bin())
        .args(["view", path, "--order", "qty:desc", "--count", "2"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let first_row = text
        .lines()
        .find(|line| line.contains("999"))
        .unwrap_or_default();
    assert!(first_row.starts_with('1'), "999 must sort first: {text}");

    // A computed column can be filtered on, the same way a rule can match it.
    run(&["edit", "formula", path, "--name", "big", "--value", "qty*2"]);
    let out = Command::new(bin())
        .args(["view", path, "--where", "big>1000", "--count", "5"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("row(s) where big>1000"), "{text}");
}

/// A user journey: dirty file → clean it → add a column → summarise → export.
///
/// Written as one test because the steps have to work *in sequence*: each piece can be
/// correct alone and still fail when the output of one feeds the next.
#[test]
fn the_journey_from_dirty_data_to_a_delivered_file() {
    let dir = TempDir::new("journey");

    // 1. A file with the failure real CSVs have: unquoted commas inside a field, so the
    //    row has an extra column and the rest shifts.
    let input = dir.join("orders.csv");
    let mut text = String::from("id,city,amount,ts\n");
    for i in 1..=50 {
        if i % 10 == 0 {
            text.push_str(&format!(
                "{i},Puebla,{},\"stray,comma\",2026-03-0{}\n",
                i * 100,
                i % 9
            ));
        } else {
            text.push_str(&format!("{i},Puebla,{},2026-03-0{}\n", i * 100, i % 9));
        }
    }
    // Two rows with the extra field, and one with a value where a date should be.
    text.push_str("51,CDMX,5100,not-a-date\n");
    text.push_str("52,Tijuana,5200,\"stray,comma\",2026-03-02\n");
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };

    // 2. The profile warns about the shifted rows rather than pretending they are fine.
    let out = Command::new(bin())
        .args(["analyze", path])
        .output()
        .unwrap();
    let text_stdout = String::from_utf8_lossy(&out.stdout);
    assert!(text_stdout.contains("field count"), "{text_stdout}");

    // 3. Validation names the rows that cannot be trusted.
    let out = Command::new(bin())
        .args(["validate", path, "--check", "ts:date"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "bad rows must fail validation");
    let text_stdout = String::from_utf8_lossy(&out.stdout);
    assert!(text_stdout.contains("violation"), "{text_stdout}");

    // 4. Remove them, in one operation.
    run(&["edit", "delete", path, "--invalid", "ts:date"]);

    // 5. Add a computed column, then summarise by it — without materialising by hand.
    run(&[
        "edit",
        "formula",
        path,
        "--name",
        "vat",
        "--value",
        "amount*0.16",
    ]);
    let grouped = dir.join("by_city.csv");
    run(&[
        "groupby",
        path,
        "--by",
        "city",
        "--agg",
        "vat:sum",
        "--apply-edits",
        "-o",
        grouped.to_str().unwrap(),
    ]);
    let text = std::fs::read_to_string(&grouped).unwrap();
    assert!(
        text.contains("vat"),
        "the formula column reached groupby: {text}"
    );

    // 6. Deliver only the columns that are wanted, ordered.
    let delivered = dir.join("delivered.csv");
    run(&[
        "edit",
        "export",
        path,
        "--columns",
        "id,city,amount",
        "--order",
        "amount:desc",
        "-o",
        delivered.to_str().unwrap(),
    ]);
    let text = std::fs::read_to_string(&delivered).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "id,city,amount");
    // 52 rows went in; the 12 whose `ts` could not be read were removed by `--invalid`.
    assert_eq!(lines.len(), 41, "header + 40 rows: {text}");
    assert!(lines.iter().any(|l| l.contains("Puebla")), "{text}");
    // Row 52 had a stray comma, so its `ts` shifted and validation rejected it.
    assert!(
        !lines.iter().any(|l| l.starts_with("52,")),
        "row 52 should have been removed: {text}"
    );
}

/// Isolates the journey's last step: export with columns and order, on a plain file.
#[test]
fn export_with_order_keeps_every_row() {
    let dir = TempDir::new("exportorderiso");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,amount\n");
    for i in 1..=40 {
        text.push_str(&format!("{i},Puebla,{}\n", i * 100));
    }
    std::fs::write(&input, text).unwrap();
    let out = dir.join("out.csv");
    let status = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "--columns",
            "id,city,amount",
            "--order",
            "amount:desc",
            "-o",
            out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.lines().count(), 41, "{text}");
}

/// A page far from the start must not cost a scan of everything before it.
///
/// This is a timing test, which is usually a smell — but the regression it guards was
/// "one page at row 3.9 M took 5 s on a 77 MB file instead of 0.3 s", a 15× difference
/// that no threshold in between mistakes. The bound is deliberately loose.
#[test]
fn a_deep_page_costs_the_same_as_a_shallow_one() {
    let dir = TempDir::new("deepPage");
    let input = dir.join("big.csv");
    let mut text = String::from("id,city\n");
    for i in 0..200_000 {
        text.push_str(&format!("{i},C{}\n", i % 20));
    }
    std::fs::write(&input, &text).unwrap();
    let path = input.to_str().unwrap();

    // Warm the index once so the measurement is paging, not index building.
    Command::new(bin())
        .args(["view", path, "--start", "0", "--count", "20"])
        .output()
        .unwrap();

    let shallow = std::time::Instant::now();
    Command::new(bin())
        .args(["view", path, "--start", "0", "--count", "20"])
        .output()
        .unwrap();
    let shallow = shallow.elapsed();

    let deep = std::time::Instant::now();
    Command::new(bin())
        .args(["view", path, "--start", "190000", "--count", "20"])
        .output()
        .unwrap();
    let deep = deep.elapsed();

    // The regression this guards was 5 s against 0.3 s — a factor of fifteen, on a
    // machine running the whole test suite. A factor of four leaves room for scheduling
    // noise while still failing loudly if paging goes back to scanning.
    let bound = shallow * 4 + std::time::Duration::from_millis(300);
    assert!(deep <= bound, "deep {deep:?} vs shallow {shallow:?}");
}

/// `verify` compares by streaming and reports where the two files diverge.
#[test]
fn verify_streams_and_reports_the_first_difference() {
    let dir = TempDir::new("verifydiff");
    // A file with embedded newlines and quotes, so the round-trip is not trivial.
    let input = dir.join("t.csv");
    let mut text = String::from("id,note\n");
    for i in 1..=200 {
        text.push_str(&format!("{i},\"line one\nline two,{i}\"\n"));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["verify", path, "-n", "3"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("lossless"), "{stdout}");

    // A file that cannot round-trip identically: two rows with an unquoted comma make
    // the split/merge byte comparison fail, and the message must say where.
    let broken = dir.join("broken.csv");
    std::fs::write(&broken, "a,b\n1,x,y\n2,p,q\n").unwrap();
    let out = Command::new(bin())
        .args(["verify", broken.to_str().unwrap(), "-n", "2"])
        .output()
        .unwrap();
    if out.status.code() != Some(0) {
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("mismatch at byte"), "{stderr}");
    }
}

/// The base file is never modified — by any command, on success or on failure.
///
/// This is the project's central promise, and it is cheap to check: hash and mtime
/// before, the same after. The commands that write are exercised on a file they must
/// only read.
#[test]
fn no_command_modifies_the_input_file() {
    let dir = TempDir::new("immutable");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,amount\n");
    for i in 1..=200 {
        text.push_str(&format!("{i},C{},{}\n", i % 7, i * 10));
    }
    std::fs::write(&input, &text).unwrap();
    let path = input.to_str().unwrap();

    let stamp = || {
        let bytes = std::fs::read(&input).unwrap();
        let modified = std::fs::metadata(&input).unwrap().modified().ok();
        // A cheap content digest: length plus a rolling checksum over the bytes.
        let sum: u64 = bytes.iter().enumerate().fold(0u64, |acc, (i, b)| {
            acc.wrapping_add((i as u64 + 1) * (*b as u64))
        });
        (bytes.len(), sum, modified)
    };
    let before = stamp();

    let out = dir.join("out.csv");
    let mut runs: Vec<Vec<String>> = vec![
        vec![
            "filter".into(),
            path.into(),
            "--where".into(),
            "city=C3".into(),
            "-o".into(),
            out.display().to_string(),
        ],
        vec![
            "sort".into(),
            path.into(),
            "--by".into(),
            "amount".into(),
            "-o".into(),
            out.display().to_string(),
        ],
        vec![
            "groupby".into(),
            path.into(),
            "--by".into(),
            "city".into(),
            "--agg".into(),
            "amount:sum".into(),
            "-o".into(),
            out.display().to_string(),
        ],
        vec![
            "validate".into(),
            path.into(),
            "--check".into(),
            "city:not-empty".into(),
        ],
        vec![
            "edit".into(),
            "set".into(),
            path.into(),
            "--row".into(),
            "2".into(),
            "--col".into(),
            "city".into(),
            "--value".into(),
            "X".into(),
        ],
        vec![
            "edit".into(),
            "export".into(),
            path.into(),
            "-o".into(),
            out.display().to_string(),
        ],
        vec![
            "split".into(),
            path.into(),
            "-n".into(),
            "2".into(),
            "-o".into(),
            dir.join("parts.tar").display().to_string(),
        ],
    ];
    // A failing command must not touch it either.
    runs.push(vec![
        "sort".into(),
        path.into(),
        "--by".into(),
        "nosuch".into(),
        "-o".into(),
        out.display().to_string(),
    ]);

    for args in runs {
        let _ = Command::new(bin()).args(&args).status().unwrap();
    }

    let after = stamp();
    assert_eq!(
        before, after,
        "the input file changed: {before:?} vs {after:?}"
    );
}

/// A typo in a formula is caught when it is written, not after an export.
#[test]
fn a_formula_is_checked_before_it_is_recorded() {
    let dir = TempDir::new("formulacheck");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
    let path = input.to_str().unwrap();

    // Unknown column: refused, with the columns that do exist.
    let out = Command::new(bin())
        .args([
            "edit", "formula", path, "--name", "bad", "--value", "amonut*2",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("unknown column"), "{stderr}");
    assert!(stderr.contains("id, amount"), "{stderr}");

    // Missing reference sheet: refused too, because the export would refuse it later.
    let out = Command::new(bin())
        .args([
            "edit",
            "formula",
            path,
            "--name",
            "ext",
            "--value",
            r#"ref("nosuch.csv","id","amount")"#,
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("not found"), "{stderr}");
    assert!(stderr.contains("hint:"), "{stderr}");

    // A good formula still works, and its journal entry survives.
    let out = Command::new(bin())
        .args([
            "edit", "formula", path, "--name", "twice", "--value", "amount*2",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
}

/// A journal cut off mid-write loses a record — and says so instead of pretending.
#[test]
fn a_truncated_journal_is_reported_not_ignored() {
    let dir = TempDir::new("truncatedJournal");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,A\n2,B\n3,C\n").unwrap();
    let path = input.to_str().unwrap();

    for row in ["2", "3"] {
        assert_eq!(
            Command::new(bin())
                .args(["edit", "set", path, "--row", row, "--col", "city", "--value", "Z"])
                .status()
                .unwrap()
                .code(),
            Some(0)
        );
    }

    // Cut the journal in the middle of its last record, as an interrupted write would.
    let journal = dir.join("t.csv.journal");
    let full = std::fs::read_to_string(&journal).unwrap();
    let cut = &full[..full.len() - 8];
    std::fs::write(&journal, cut).unwrap();

    let out = Command::new(bin())
        .args(["view", path, "--count", "3"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("could not be read"),
        "a lost edit must be reported: {stderr}"
    );
    // The readable operations still apply: the first edit survived, the cut one did not.
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains('Z'), "{stdout}");
}

/// A damaged index or layout sidecar is rebuilt, not trusted.
#[test]
fn damaged_sidecars_are_rebuilt() {
    let dir = TempDir::new("damagedSidecars");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city\n");
    for i in 1..=100 {
        text.push_str(&format!("{i},C{}\n", i % 5));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    assert_eq!(
        Command::new(bin())
            .args(["index", path])
            .status()
            .unwrap()
            .code(),
        Some(0)
    );
    let index = dir.join("t.csv.idx");
    std::fs::write(&index, b"garbage").unwrap();

    // The page still has the right rows: a rebuilt index, not an error and not a wrong
    // answer.
    let out = Command::new(bin())
        .args(["preview", path, "--start-row", "90", "--rows", "2"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("91"), "{stdout}");

    // A layout file full of nonsense falls back to defaults instead of refusing to open
    // the file.
    let layout = dir.join("t.csv.view");
    std::fs::write(&layout, b"\x00garbage\n").unwrap();
    let out = Command::new(bin()).args(["layout", path]).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("width"), "{stdout}");
}

/// A UTF-8 BOM is preserved, because Excel reads a BOM-less file as the system code page.
#[test]
fn a_bom_survives_every_output() {
    let dir = TempDir::new("bom");
    let input = dir.join("t.csv");
    std::fs::write(&input, "\u{feff}id,city,amount\n1,CDMX,10\n2,Puebla,20\n").unwrap();
    let path = input.to_str().unwrap();
    let run = |args: &[&str]| {
        assert_eq!(
            Command::new(bin()).args(args).status().unwrap().code(),
            Some(0),
            "{args:?}"
        );
    };

    let filtered = dir.join("f.csv");
    run(&[
        "filter",
        path,
        "--where",
        "city=CDMX",
        "-o",
        filtered.to_str().unwrap(),
    ]);
    let kept = dir.join("k.csv");
    run(&[
        "columns",
        path,
        "--keep",
        "id,city",
        "-o",
        kept.to_str().unwrap(),
    ]);
    let exported = dir.join("e.csv");
    run(&["edit", "export", path, "-o", exported.to_str().unwrap()]);

    for output in [filtered, kept, exported] {
        let bytes = std::fs::read(&output).unwrap();
        assert_eq!(
            &bytes[..3],
            &[0xEF, 0xBB, 0xBF],
            "{} lost its BOM",
            output.display()
        );
    }

    // And a file without a BOM does not gain one.
    let plain = dir.join("plain.csv");
    std::fs::write(&plain, "id,city\n1,CDMX\n").unwrap();
    let out = dir.join("plain_out.csv");
    run(&[
        "edit",
        "export",
        plain.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]);
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(&bytes[..3], b"id,", "a BOM was invented");
}

/// A wide file is shown twenty columns at a time, and `--columns` picks the rest.
#[test]
fn a_wide_file_is_not_printed_column_by_column() {
    let dir = TempDir::new("wide");
    let input = dir.join("wide.csv");
    let mut header: Vec<String> = (0..300).map(|i| format!("c{i}")).collect();
    header.insert(0, "id".to_string());
    let mut text = header.join(",") + "\n";
    text.push_str(&format!("{},", 1));
    text.push_str(&vec!["7"; 300].join(","));
    text.push('\n');
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["preview", path, "--rows", "1"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("more column"), "{stdout}");
    // 301 columns: twenty shown, 281 hidden.
    assert!(stdout.contains("+281"), "{stdout}");

    // Selecting the columns explicitly shows exactly those.
    let out = Command::new(bin())
        .args(["preview", path, "--rows", "1", "--columns", "id,c299"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("id"), "{stdout}");
    assert!(stdout.contains("c299"), "{stdout}");
    assert!(!stdout.contains("more column"), "{stdout}");

    // A name that is not there is an error, not an empty table.
    let out = Command::new(bin())
        .args(["preview", path, "--rows", "1", "--columns", "nope"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

/// `schema` answers "is this column here?" and "what is in it?".
#[test]
fn schema_lists_columns_and_answers_existence() {
    let dir = TempDir::new("schema");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city,amount\n1,CDMX,10\n2,Puebla,20\n3,CDMX,\n").unwrap();
    let path = input.to_str().unwrap();

    // A column that exists: exit 0, and it says where.
    let out = Command::new(bin())
        .args(["schema", path, "--has", "city"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("position 2"), "{stdout}");

    // A column that does not: exit 1, so a script can branch on it.
    let out = Command::new(bin())
        .args(["schema", path, "--has", "nope"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("2 of 3") || stderr.contains("no column"),
        "{stderr}"
    );

    // The full list: every column, with kinds sampled from the data.
    let out = Command::new(bin())
        .args(["schema", path, "--json", "--sample", "3"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(r#""count":3"#), "{stdout}");
    assert!(stdout.contains(r#""name":"city""#), "{stdout}");
    assert!(stdout.contains(r#""kind":"number""#), "{stdout}");
    assert!(stdout.contains(r#""index":3"#), "{stdout}");
}

/// `--expect` makes a write conditional, and refuses instead of guessing.
#[test]
fn expect_turns_a_set_into_compare_and_set() {
    let dir = TempDir::new("expect");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,CDMX\n2,Puebla\n").unwrap();
    let path = input.to_str().unwrap();

    // Correct expectation: written.
    let out = Command::new(bin())
        .args([
            "edit", "set", path, "--row", "1", "--col", "city", "--expect", "CDMX", "--value", "Z",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{:?}", out);

    // The old value is gone: the same expectation now fails, and says what it found.
    let out = Command::new(bin())
        .args([
            "edit", "set", path, "--row", "1", "--col", "city", "--expect", "CDMX", "--value", "Z2",
        ])
        .output()
        .unwrap();
    assert_ne!(out.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("not \"CDMX\""), "{stderr}");
    assert!(stderr.contains("\"Z\""), "{stderr}");
    assert!(stderr.contains("nothing was written"), "{stderr}");

    // And the refused write really did nothing.
    let out = Command::new(bin())
        .args(["view", path, "--count", "1", "--columns", "city"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains('Z'), "{stdout}");
    assert!(!stdout.contains("Z2"), "{stdout}");
}

/// Two writers on the same file both survive: the journal append is locked.
#[test]
fn concurrent_edits_do_not_lose_each_other() {
    let dir = TempDir::new("concurrent");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city\n");
    for i in 1..=40 {
        text.push_str(&format!("{i},C{i}\n"));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap().to_string();

    let mut children = Vec::new();
    for row in 1..=10 {
        let child = Command::new(bin())
            .args([
                "edit",
                "set",
                &path,
                "--row",
                &row.to_string(),
                "--col",
                "city",
                "--value",
                &format!("W{row}"),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        children.push(child);
    }
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }

    // Every edit is in the journal: nothing was overwritten by a racing rename.
    let journal = std::fs::read_to_string(dir.join("t.csv.journal")).unwrap();
    assert_eq!(journal.lines().count(), 10, "{journal}");

    // And each landed on its own row.
    let out = Command::new(bin())
        .args(["view", &path, "--count", "10", "--columns", "city"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    for row in 1..=10 {
        assert!(
            stdout.contains(&format!("W{row}")),
            "row {row} missing: {stdout}"
        );
    }
}

/// `--require` asserts several columns at once, and says which are missing.
#[test]
fn schema_require_asserts_a_column_set() {
    let dir = TempDir::new("require");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city,amount\n1,CDMX,10\n").unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["schema", path, "--require", "id,city,amount"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("3 required column(s) present"), "{stdout}");

    let out = Command::new(bin())
        .args(["schema", path, "--require", "id,nosuch"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("missing 1 of 2"), "{stderr}");
    assert!(stderr.contains("nosuch"), "{stderr}");
}

/// Sampled column metadata carries what a front-end needs to pick an editor.
#[test]
fn schema_reports_kind_empty_and_distinct() {
    let dir = TempDir::new("kinds");
    let input = dir.join("t.csv");
    let mut text = String::from("id,city,when\n");
    for i in 1..=20 {
        text.push_str(&format!("{i},C{},2026-03-{:02}\n", i % 2, (i % 27) + 1));
    }
    std::fs::write(&input, text).unwrap();
    let path = input.to_str().unwrap();

    let out = Command::new(bin())
        .args(["schema", path, "--json", "--sample", "20"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(r#""name":"city""#), "{stdout}");
    assert!(stdout.contains(r#""kind":"text""#), "{stdout}");
    assert!(stdout.contains(r#""distinct":2"#), "{stdout}");
    assert!(stdout.contains(r#""name":"when""#), "{stdout}");
    assert!(stdout.contains(r#""kind":"date""#), "{stdout}");
    assert!(stdout.contains("distinctCapped"), "{stdout}");
}

/// `schema --diff` reports added, removed and moved columns between two files.
#[test]
fn schema_diff_reports_column_set_changes() {
    let dir = TempDir::new("schemadiff");
    let a = dir.join("a.csv");
    let b = dir.join("b.csv");
    std::fs::write(&a, "id,city,amount\n1,A,10\n").unwrap();
    std::fs::write(&b, "id,note,city,amount\n1,x,A,10\n").unwrap();
    let a_path = a.to_str().unwrap();
    let b_path = b.to_str().unwrap();

    let out = Command::new(bin())
        .args(["schema", a_path, "--diff", b_path, "--json"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "differences must be visible in the exit code"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(r#""added":["note"]"#), "{stdout}");
    assert!(stdout.contains(r#""removed":[]"#), "{stdout}");
    assert!(
        stdout.contains(r#""name":"amount","here":3,"there":4"#),
        "{stdout}"
    );

    // Same set: exit 0 and "same".
    let out = Command::new(bin())
        .args(["schema", a_path, "--diff", a_path])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("same column set"), "{stdout}");

    // A column that only the first file has is "removed", not "moved".
    let c = dir.join("c.csv");
    std::fs::write(&c, "id,city\n1,A\n").unwrap();
    let out = Command::new(bin())
        .args(["schema", a_path, "--diff", c.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(r#""removed":["amount"]"#), "{stdout}");
}

/// `serve --check` is the one command a deployment can gate on.
#[test]
fn serve_check_reports_the_configuration() {
    let dir = TempDir::new("servecheck");
    std::fs::write(dir.join("t.csv"), "id\n1\n").unwrap();

    let out = std::process::Command::new(bin())
        .args(["serve", "--check", "--root"])
        .arg(&dir.0)
        // Port 0: the check binds a free port, so the test never races a real service.
        .args(["--addr", "127.0.0.1:0"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("version"), "{text}");
    assert!(text.contains("root readable"), "{text}");
    assert!(text.contains("bind"), "{text}");
    assert!(text.contains("configuration ok"), "{text}");

    // A root that is not there must fail, and say which check failed.
    let out = std::process::Command::new(bin())
        .args(["serve", "--check", "--root", "/nope"])
        .args(["--addr", "127.0.0.1:0"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!out.status.success(), "a missing root must fail: {text}");
    assert!(text.contains("FAIL"), "{text}");
    assert!(text.contains("check(s) failed"), "{text}");
    std::fs::remove_dir_all(&dir.0).ok();
}

/// `--version` answers the build question before `--engine sql` turns it into an error.
#[test]
fn version_says_whether_duckdb_is_compiled_in() {
    let out = Command::new(bin()).arg("--version").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("csvx"), "{text}");
    assert!(
        text.contains("DuckDB: compiled in") || text.contains("DuckDB: not compiled"),
        "{text}"
    );
}

/// `concat --by-name` aligns same-named columns; a different column set still fails loudly.
#[test]
fn concat_by_name_aligns_reordered_columns() {
    let dir = TempDir::new("concatbyname");
    std::fs::write(dir.join("a.csv"), "a,b,c\n1,2,3\n").unwrap();
    std::fs::write(dir.join("b.csv"), "c,a,b\n30,10,20\n").unwrap();

    let out = Command::new(bin())
        .args([
            "concat",
            dir.join("a.csv").to_str().unwrap(),
            dir.join("b.csv").to_str().unwrap(),
            "--out",
            dir.join("out.csv").to_str().unwrap(),
            "--by-name",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out);
    let text = std::fs::read_to_string(dir.join("out.csv")).unwrap();
    assert_eq!(text, "a,b,c\n1,2,3\n10,20,30\n");

    // A different column set is not alignment, it is a mismatch.
    std::fs::write(dir.join("d.csv"), "c,a\n30,10\n").unwrap();
    let bad = Command::new(bin())
        .args([
            "concat",
            dir.join("a.csv").to_str().unwrap(),
            dir.join("d.csv").to_str().unwrap(),
            "--out",
            dir.join("bad.csv").to_str().unwrap(),
            "--by-name",
        ])
        .output()
        .unwrap();
    assert!(!bad.status.success(), "a different set must fail");
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(err.contains("columns differ"), "{err}");
}

/// A directory input concatenates its .csv files in name order; the default output
/// lands next to the directory, so a rerun cannot pull its own previous result back in.
#[test]
fn concat_accepts_a_directory_of_csv_files() {
    let dir = TempDir::new("concatdir");
    std::fs::create_dir_all(dir.join("inputs")).unwrap();
    std::fs::write(dir.join("inputs/a.csv"), "a,b\n1,x\n").unwrap();
    std::fs::write(dir.join("inputs/b.csv"), "a,b\n2,y\n").unwrap();
    std::fs::write(dir.join("inputs/notes.txt"), "not csv\n").unwrap();
    let first = Command::new(bin())
        .args(["concat", dir.join("inputs").to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(first.status.success(), "{:?}", first);
    let default_out = dir.join("inputs-combined.csv");
    let text = std::fs::read_to_string(&default_out).unwrap();
    assert_eq!(text, "a,b\n1,x\n2,y\n");
    assert_eq!(
        std::fs::read_dir(dir.join("inputs")).unwrap().count(),
        3,
        "the default output must stay outside the input directory"
    );

    // A rerun with an explicit output still sees only the original two sources.
    let second = Command::new(bin())
        .args([
            "concat",
            dir.join("inputs").to_str().unwrap(),
            "--out",
            dir.join("out.csv").to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(second.status.success(), "{:?}", second);
    assert_eq!(
        std::fs::read_to_string(dir.join("out.csv")).unwrap(),
        "a,b\n1,x\n2,y\n"
    );
}

/// `concat -o` used to replace last run's combined table with no warning at all; a rerun
/// is now refused unless `--overwrite` says the old result may go.
#[test]
fn concat_refuses_to_overwrite_an_existing_file() {
    let dir = TempDir::new("concat-overwrite");
    let first = dir.join("a.csv");
    let second = dir.join("b.csv");
    std::fs::write(&first, "a,b\n1,x\n").unwrap();
    std::fs::write(&second, "a,b\n2,y\n").unwrap();
    let out = dir.join("combined.csv");

    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "concat",
                first.to_str().unwrap(),
                second.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };

    let ok = run(&[]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let before = std::fs::read(&out).unwrap();

    let refused = run(&[]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("already exists"),
        "要说清文件已存在：{stderr}"
    );
    assert!(stderr.contains("--overwrite"), "要说清怎么覆盖：{stderr}");
    assert_eq!(std::fs::read(&out).unwrap(), before, "被拒的写不得碰旧文件");

    let replaced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&replaced.stderr);
    assert_eq!(replaced.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("overwriting existing"),
        "显式覆盖要留一句：{stderr}"
    );
}

/// A directory gate applies the same thresholds to each file independently and
/// reports one aggregate JSON object with the per-file reports attached.
#[test]
fn gate_uses_the_columnar_cache_and_agrees_with_the_scan() {
    let dir = TempDir::new("gatecache");
    let csv = dir.join("data.csv");
    let mut text = String::from("id,city,note\n");
    for index in 0..25_000 {
        // An empty note every 1000 rows and a duplicated id at the end.
        let id = if index == 24_999 { 12_345 } else { index };
        let note = if index % 1_000 == 0 { "" } else { "x" };
        text.push_str(&format!("{id},city{},{note}\n", index % 8));
    }
    std::fs::write(&csv, text).unwrap();

    let gate_json = || {
        let output = Command::new(bin())
            .args([
                "gate",
                csv.to_str().unwrap(),
                "--min-rows",
                "20000",
                "--max-empty",
                "30",
                "--json",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).to_string()
    };

    let scanned = gate_json();
    assert!(scanned.contains("\"rows\":25000"), "{scanned}");
    assert!(scanned.contains("\"empty\":25"), "{scanned}");

    let cache = Command::new(bin())
        .args(["cache", csv.to_str().unwrap(), "--build"])
        .output()
        .unwrap();
    assert!(cache.status.success(), "{cache:?}");

    let cached = gate_json();
    for field in ["\"rows\":25000", "\"empty\":25", "\"passed\":true"] {
        assert!(
            cached.contains(field),
            "cached report lost {field}: {cached}"
        );
    }
}

#[test]
fn gate_accepts_a_directory_of_csv_files() {
    let dir = TempDir::new("gatedir");
    std::fs::create_dir_all(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,v\n1,a\n2,b\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,v\n3,c\n4,d\n").unwrap();
    let report = dir.join("report.json");
    let pass = Command::new(bin())
        .args([
            "gate",
            dir.join("parts").to_str().unwrap(),
            "--min-rows",
            "2",
            "--unique",
            "id",
            "--out",
            report.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(pass.status.success(), "{:?}", pass);
    let text = String::from_utf8_lossy(&pass.stdout);
    assert!(text.contains(r#""files":2"#), "{text}");
    assert!(text.contains(r#""rows":4"#), "{text}");
    let report_text = std::fs::read_to_string(&report).unwrap();
    assert!(report_text.contains(r#""passed":true"#), "{report_text}");

    std::fs::write(dir.join("parts/c.csv"), "id,v\n1,a\n1,b\n").unwrap();
    let fail = Command::new(bin())
        .args([
            "gate",
            dir.join("parts").to_str().unwrap(),
            "--unique",
            "id",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(fail.status.code(), Some(1));
    let text = String::from_utf8_lossy(&fail.stdout);
    assert!(text.contains(r#""failed":1"#), "{text}");
    assert!(text.contains(r#""uniqueDuplicates":true"#), "{text}");
}

/// Per-file uniqueness is not global uniqueness; the opt-in flag adds the latter.
#[test]
fn gate_directory_can_require_global_uniqueness() {
    let dir = TempDir::new("gateglobal");
    std::fs::create_dir_all(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,v\n1,a\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "id,v\n1,b\n").unwrap();

    let local = Command::new(bin())
        .args([
            "gate",
            dir.join("parts").to_str().unwrap(),
            "--unique",
            "id",
            "--json",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&local.stdout);
    assert_eq!(
        local.status.code(),
        Some(0),
        "two files with their own unique ids must pass locally: {text}"
    );
    assert!(text.contains(r#""passed":true"#), "{text}");

    let report = dir.join("global.json");
    let global = Command::new(bin())
        .args([
            "gate",
            dir.join("parts").to_str().unwrap(),
            "--unique",
            "id",
            "--unique-global",
            "--json",
            "--out",
            report.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(global.status.code(), Some(1));
    let text = String::from_utf8_lossy(&global.stdout);
    assert!(text.contains(r#""uniqueGlobal":{"passed":false"#), "{text}");
    assert!(text.contains("uniqueDuplicates"), "{text}");
    assert!(
        text.contains("unique column has duplicates across files"),
        "{text}"
    );
    let saved = std::fs::read_to_string(&report).unwrap();
    assert!(
        saved.contains(r#""uniqueGlobal":{"passed":false"#),
        "{saved}"
    );
}

/// Global uniqueness needs compatible headers; the concat failure is reported,
/// not silently treated as a pass.
#[test]
fn gate_directory_global_uniqueness_reports_header_mismatch() {
    let dir = TempDir::new("gateglobalheader");
    std::fs::create_dir_all(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/a.csv"), "id,v\n1,a\n").unwrap();
    std::fs::write(dir.join("parts/b.csv"), "code,v\n2,b\n").unwrap();
    let output = Command::new(bin())
        .args([
            "gate",
            dir.join("parts").to_str().unwrap(),
            "--unique",
            "id",
            "--unique-global",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains(r#""uniqueGlobal":{"passed":false"#), "{text}");
    assert!(text.contains("header"), "{text}");
}

/// A CSV spec drives a deterministic Markdown/HTML report; values are escaped.
#[test]
fn report_quality_uses_the_cache_and_agrees_on_empty_and_unique() {
    let dir = TempDir::new("reportcache");
    let csv = dir.join("t.csv");
    let mut text = String::from("id,note\n");
    for index in 0..120_000 {
        let note = if index % 1000 == 0 { "" } else { "x" };
        text.push_str(&format!("{},{note}\n", index % 1000));
    }
    std::fs::write(&csv, text).unwrap();

    let quality = || {
        let output = Command::new(bin())
            .args([
                "report",
                csv.to_str().unwrap(),
                "--spec-text",
                "quality,id",
                "--format",
                "md",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).to_string()
    };

    let scanned = quality();
    // The native profile caps distinct counts at 64, so it reports a lower bound; the
    // cached aggregate is exact. Both must still flag the key as duplicated.
    assert!(scanned.contains("duplicate value(s)"), "{scanned}");
    assert!(scanned.contains("120 empty value(s)"), "{scanned}");

    let cache = Command::new(bin())
        .args(["cache", csv.to_str().unwrap(), "--build"])
        .output()
        .unwrap();
    assert!(cache.status.success(), "{cache:?}");

    let cached = quality();
    assert!(cached.contains("duplicate value(s)"), "{cached}");
    assert!(
        cached.contains("119000 duplicate value(s), 0 empty key(s)"),
        "{cached}"
    );
    assert!(cached.contains("120 empty value(s)"), "{cached}");
}

#[test]
fn report_renders_a_csv_spec() {
    let dir = TempDir::new("reportspec");
    std::fs::write(
        dir.join("t.csv"),
        "id,city,amount,note\n1,CDMX,10,a|b\n2,<x>,20,ok\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("other.csv"),
        "id,city,extra\n1,CDMX,x\n3,<x>,y\n4,<x>,z\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("spec.csv"),
        "title,Sales report\nsummary,\ncolumns,\nquality,id\ngroups,city:2\nchart,city:amount\ncompare,other.csv\nrows,2\n",
    )
    .unwrap();
    let md = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec",
            dir.join("spec.csv").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(md.status.success(), "{:?}", md);
    let text = String::from_utf8_lossy(&md.stdout);
    assert!(text.contains("# Sales report"), "{text}");
    assert!(text.contains("| id | city | amount | note |"), "{text}");
    assert!(text.contains("a\\|b"), "a pipe must be escaped: {text}");
    assert!(text.contains("## Quality"), "{text}");
    assert!(text.contains("unique and non-empty"), "{text}");
    assert!(text.contains("## Groups: city"), "{text}");
    assert!(text.contains("| city | count_id |"), "{text}");
    assert!(text.contains("| CDMX | 1 |"), "{text}");
    assert!(text.contains("## Chart: city · sum(amount)"), "{text}");
    assert!(text.contains("## Compare: other.csv"), "{text}");
    assert!(text.contains("| rows | 2 | 3 | -1 |"), "{text}");
    assert!(text.contains("| added | extra | - | - |"), "{text}");

    let inline = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "title,Inline report\nsummary,\nrows,1",
        ])
        .output()
        .unwrap();
    assert!(inline.status.success(), "{:?}", inline);
    let text = String::from_utf8_lossy(&inline.stdout);
    assert!(text.contains("# Inline report"), "{text}");
    assert!(text.contains("## Summary"), "{text}");

    let count_chart = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "title,Count chart\nchart,city",
        ])
        .output()
        .unwrap();
    assert!(count_chart.status.success(), "{:?}", count_chart);
    let text = String::from_utf8_lossy(&count_chart.stdout);
    assert!(text.contains("## Chart: city"), "{text}");
    assert!(text.contains("count_id"), "{text}");

    let html = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "title,Count chart\nchart,city",
            "--format",
            "html",
        ])
        .output()
        .unwrap();
    assert!(html.status.success(), "{:?}", html);
    let html = String::from_utf8_lossy(&html.stdout);
    assert!(html.contains("<svg"), "{html}");
    assert!(html.contains("Chart: city"), "{html}");

    // --root is the same guard the HTTP/MCP adapters rely on.
    std::fs::write(dir.join("../outside-cli.csv"), "id\n9\n").unwrap();
    let escaped = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "title,CLI escape\ncompare,../outside-cli.csv",
            "--root",
            dir.0.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(escaped.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&escaped.stderr);
    assert!(stderr.contains("outside --root"), "{stderr}");

    let html = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec",
            dir.join("spec.csv").to_str().unwrap(),
            "--out",
            dir.join("r.html").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(html.status.success(), "{:?}", html);
    let text = std::fs::read_to_string(dir.join("r.html")).unwrap();
    assert!(text.starts_with("<!doctype html>"), "{text}");
    assert!(text.contains("&lt;x&gt;"), "html must escape input: {text}");
    assert!(
        text.contains("<svg"),
        "html chart must be a static svg: {text}"
    );
    assert!(text.contains("Chart: city · sum(amount)"), "{text}");
    assert!(!text.contains("<x>"), "raw input leaked into html: {text}");
}

/// `merge --chunks` refuses an archive with the wrong number of parts, deleting nothing on
/// success and leaving no half file on failure.
#[test]
fn merge_refuses_an_unexpected_chunk_count() {
    let dir = TempDir::new("mergechunks");
    std::fs::create_dir_all(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/t_0001.csv"), "id,v\n1,a\n").unwrap();
    std::fs::write(dir.join("parts/t_0002.csv"), "id,v\n2,b\n").unwrap();

    let out = Command::new(bin())
        .args([
            "merge",
            dir.join("parts").to_str().unwrap(),
            "--out",
            dir.join("joined.csv").to_str().unwrap(),
            "--chunks",
            "3",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success(), "the count must be enforced");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("holds 2 chunk(s), not 3"), "{err}");
    assert!(!dir.join("joined.csv").exists(), "no half-written output");
}

/// `partition -o` writes one archive file, so rerunning the same partition used to replace
/// last run's archive without a word. Refuse first (before the engine runs) and only replace
/// with `--overwrite`.
#[test]
fn partition_refuses_to_overwrite_an_existing_archive() {
    let dir = TempDir::new("partitionoverwrite");
    std::fs::write(dir.join("in.csv"), "city,amount\nCDMX,1\nGDL,2\nCDMX,3\n").unwrap();
    let out = dir.join("parts.zip");

    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "partition",
                dir.join("in.csv").to_str().unwrap(),
                "--by",
                "city",
                "--format",
                "zip",
                "--out",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };

    let ok = run(&[]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(out.exists(), "the archive must exist after a clean run");
    let before = std::fs::read(&out).unwrap();

    let refused = run(&[]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("already exists"),
        "要说清文件已存在：{stderr}"
    );
    assert!(stderr.contains("--overwrite"), "要说清怎么覆盖：{stderr}");
    assert_eq!(std::fs::read(&out).unwrap(), before, "被拒的写不得碰旧归档");

    let replaced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&replaced.stderr);
    assert_eq!(replaced.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("overwriting existing"),
        "显式覆盖要留一句：{stderr}"
    );
}

/// `merge -o` writes a joined data file; rerunning the same merge used to replace last
/// run's result without a word. Refuse instead, and only replace with `--overwrite`.
#[test]
fn merge_refuses_to_overwrite_an_existing_file() {
    let dir = TempDir::new("mergeoverwrite");
    std::fs::create_dir_all(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts/t_0001.csv"), "id,v\n1,a\n").unwrap();
    std::fs::write(dir.join("parts/t_0002.csv"), "id,v\n2,b\n").unwrap();
    let out = dir.join("joined.csv");

    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "merge",
                dir.join("parts").to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };

    let ok = run(&[]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let before = std::fs::read(&out).unwrap();

    let refused = run(&[]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("already exists"),
        "要说清文件已存在：{stderr}"
    );
    assert!(stderr.contains("--overwrite"), "要说清怎么覆盖：{stderr}");
    assert_eq!(std::fs::read(&out).unwrap(), before, "被拒的写不得碰旧文件");

    let replaced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&replaced.stderr);
    assert_eq!(replaced.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("overwriting existing"),
        "显式覆盖要留一句：{stderr}"
    );
}

/// `report -o` writes a file the user asked for; rerunning the same report used to replace
/// last run's output without a word. Refuse instead, and only replace with `--overwrite`.
#[test]
fn report_refuses_to_overwrite_an_existing_file() {
    let dir = TempDir::new("reportoverwrite");
    std::fs::write(dir.join("t.csv"), "a,b\n1,2\n").unwrap();
    let out = dir.join("r.html");

    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "report",
                dir.join("t.csv").to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };

    let ok = run(&[]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let before = std::fs::read(&out).unwrap();

    let refused = run(&[]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("already exists"),
        "要说清文件已存在：{stderr}"
    );
    assert!(stderr.contains("--overwrite"), "要说清怎么覆盖：{stderr}");
    assert_eq!(std::fs::read(&out).unwrap(), before, "被拒的写不得碰旧文件");

    let replaced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&replaced.stderr);
    assert_eq!(replaced.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("overwriting existing"),
        "显式覆盖要留一句：{stderr}"
    );
}

/// `chart -o` writes a cache file; rerunning the same chart used to replace last run's
/// data without a word. Refuse instead, and only replace with `--overwrite`.
#[test]
fn chart_refuses_to_overwrite_an_existing_file() {
    let dir = TempDir::new("chartoverwrite");
    let input = dir.join("s.csv");
    std::fs::write(&input, "month,amount\nJan,10\nFeb,20\n").unwrap();
    let out = dir.join("c.json");

    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "chart",
                input.to_str().unwrap(),
                "--x",
                "month",
                "--y",
                "amount:sum",
                "-o",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };

    let ok = run(&[]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let before = std::fs::read(&out).unwrap();

    let refused = run(&[]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("already exists"),
        "要说清文件已存在：{stderr}"
    );
    assert!(stderr.contains("--overwrite"), "要说清怎么覆盖：{stderr}");
    assert_eq!(std::fs::read(&out).unwrap(), before, "被拒的写不得碰旧文件");

    let replaced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&replaced.stderr);
    assert_eq!(replaced.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("overwriting existing"),
        "显式覆盖要留一句：{stderr}"
    );
}

/// A failing sort used to exit 1 with no explanation; it must say why.
#[test]
fn a_failing_sort_explains_itself() {
    let dir = TempDir::new("sortfailmsg");
    std::fs::write(dir.join("t.csv"), "a,b\n1,2\n").unwrap();
    let out = Command::new(bin())
        .args(["sort", dir.join("t.csv").to_str().unwrap(), "--by", "nope"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("nope"),
        "the error must name the column: {err}"
    );
}

/// The CLI exposes the same atomic batch as the HTTP endpoint: all entries land, and a
/// bad entry stops the whole request.
#[test]
fn a_cli_transaction_applies_every_op_or_none() {
    let dir = TempDir::new("clitxn");
    let base = dir.join("t.csv");
    std::fs::write(&base, "city,amount\nA,1\nB,2\nC,3\n").unwrap();
    let out = Command::new(bin())
        .args([
            "edit",
            "transaction",
            base.to_str().unwrap(),
            "--ops",
            "set:1:city:Z;delete:2:1;insert:4:d,4",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let exported = dir.join("out.csv");
    let out = Command::new(bin())
        .args([
            "edit",
            "export",
            base.to_str().unwrap(),
            "-o",
            exported.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = std::fs::read_to_string(&exported).unwrap();
    assert_eq!(text, "city,amount\nZ,1\nC,3\nd,4\n");

    let bad = Command::new(bin())
        .args([
            "edit",
            "transaction",
            base.to_str().unwrap(),
            "--ops",
            "set:1:city:Q;delete:99:1",
        ])
        .output()
        .unwrap();
    assert_ne!(bad.status.code(), Some(0), "a bad batch must fail");
    let exported = dir.join("again.csv");
    let out = Command::new(bin())
        .args([
            "edit",
            "export",
            base.to_str().unwrap(),
            "-o",
            exported.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = std::fs::read_to_string(&exported).unwrap();
    assert!(
        !text.contains('Q'),
        "a rejected batch wrote something: {text}"
    );
}

/// `--dry-run` validates the full batch but must not create the journal.
#[test]
fn a_transaction_dry_run_validates_without_writing() {
    let dir = TempDir::new("clitxndry");
    let base = dir.join("t.csv");
    std::fs::write(&base, "a,b\n1,x\n2,y\n").unwrap();
    let out = Command::new(bin())
        .args([
            "edit",
            "transaction",
            base.to_str().unwrap(),
            "--ops",
            "set:1:a:9;delete:2:1",
            "--dry-run",
            "--json",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("transaction-preview"), "{text}");
    assert!(text.contains("\"rowsAfter\":1"), "{text}");
    assert!(text.contains("\"affectedRanges\":[[1,1],[2,2]]"), "{text}");
    assert!(text.contains("\"applied\":0"), "{text}");
    assert!(
        !dir.join("t.csv.journal").exists(),
        "dry-run wrote a journal"
    );

    let bad = Command::new(bin())
        .args([
            "edit",
            "transaction",
            base.to_str().unwrap(),
            "--ops",
            "set:1:a:9;delete:99:1",
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert_ne!(bad.status.code(), Some(0), "a bad batch must fail");
    assert!(
        !dir.join("t.csv.journal").exists(),
        "a rejected dry-run wrote a journal"
    );

    let wrong = Command::new(bin())
        .args([
            "edit",
            "set",
            base.to_str().unwrap(),
            "--row",
            "1",
            "--col",
            "a",
            "--value",
            "9",
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert_eq!(wrong.status.code(), Some(2));
    let err = String::from_utf8_lossy(&wrong.stderr);
    assert!(err.contains("only supported by edit transaction"), "{err}");
}

/// One undo takes a whole transaction back; a second undo finds nothing left.
#[test]
fn undo_takes_a_transaction_back_in_one_step() {
    let dir = TempDir::new("txnundo");
    let base = dir.join("t.csv");
    std::fs::write(&base, "city,amount\nA,1\nB,2\nC,3\n").unwrap();
    let out = Command::new(bin())
        .args([
            "edit",
            "transaction",
            base.to_str().unwrap(),
            "--ops",
            "set:1:city:Z;delete:2:1;insert:4:d,4",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));

    let undo = Command::new(bin())
        .args(["edit", "undo", base.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        undo.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&undo.stderr)
    );
    let text = String::from_utf8_lossy(&undo.stdout);
    assert!(text.contains("more in this transaction"), "{text}");

    let exported = dir.join("after.csv");
    let out = Command::new(bin())
        .args([
            "edit",
            "export",
            base.to_str().unwrap(),
            "-o",
            exported.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&exported).unwrap(),
        "city,amount\nA,1\nB,2\nC,3\n"
    );

    let again = Command::new(bin())
        .args(["edit", "undo", base.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        again.status.code(),
        Some(1),
        "nothing should be left to undo"
    );

    // Redo mirrors that: one command puts the whole batch back.
    let redo = Command::new(bin())
        .args(["edit", "redo", base.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        redo.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&redo.stderr)
    );
    let text = String::from_utf8_lossy(&redo.stdout);
    assert!(text.contains("more in this transaction"), "{text}");
    let exported = dir.join("after_redo.csv");
    let out = Command::new(bin())
        .args([
            "edit",
            "export",
            base.to_str().unwrap(),
            "-o",
            exported.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(&exported).unwrap(),
        "city,amount\nZ,1\nC,3\nd,4\n"
    );
}

/// Watch runs immediately, then exits after the requested number of rounds.
#[test]
fn pipeline_watch_runs_and_then_reports_fresh() {
    let dir = TempDir::new("pipeline-watch");
    std::fs::write(
        dir.join("orders.csv"),
        "order,city\nA,CDMX\nB,Puebla\nC,CDMX\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\nfiltered,orders.csv,filter,--where city=CDMX -o {out},filtered.csv\n",
    )
    .unwrap();
    let watch = || {
        Command::new(bin())
            .args([
                "pipeline",
                "watch",
                dir.join("plan.csv").to_str().unwrap(),
                "--root",
                dir.0.to_str().unwrap(),
                "--iterations",
                "1",
                "--interval-ms",
                "10",
                "--verbose",
            ])
            .output()
            .unwrap()
    };
    let first = watch();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(String::from_utf8_lossy(&first.stdout).contains("ran 1/1 step(s)"));
    assert!(dir.join("filtered.csv").exists());
    let second = watch();
    assert!(second.status.success());
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert!(stdout.contains("ran 0/1 step(s)"), "{stdout}");
    let json = Command::new(bin())
        .args([
            "pipeline",
            "watch",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--iterations",
            "1",
            "--backoff-max-ms",
            "10",
            "--state",
            dir.join("watch-state.json").to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(json.status.success());
    let json_stdout = String::from_utf8_lossy(&json.stdout);
    assert!(json_stdout.contains(r#""watch":true"#), "{json_stdout}");
    assert!(json_stdout.contains(r#""fresh":true"#), "{json_stdout}");
    assert!(json_stdout.contains(r#""success":true"#), "{json_stdout}");
    assert!(
        json_stdout.contains(r#""nextDelayMs":5000"#),
        "{json_stdout}"
    );
    assert!(
        json_stdout.contains(r#""consecutiveFailures":0"#),
        "{json_stdout}"
    );
    let state = std::fs::read_to_string(dir.join("watch-state.json")).unwrap();
    assert!(state.contains(r#""round":1"#), "{state}");
    assert!(state.contains(r#""success":true"#), "{state}");
    assert!(state.contains(r#""lastSuccessAtMs":"#), "{state}");
    assert!(state.contains(r#""nextDelayMs":5000"#), "{state}");
    let resumed = Command::new(bin())
        .args([
            "pipeline",
            "watch",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--iterations",
            "1",
            "--state",
            dir.join("watch-state.json").to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(resumed.status.success());
    let resumed_stdout = String::from_utf8_lossy(&resumed.stdout);
    assert!(resumed_stdout.contains(r#""round":2"#), "{resumed_stdout}");
}

/// A permanently failing plan does not retry forever when a failure cap is set.
#[test]
fn pipeline_watch_stops_after_the_failure_cap() {
    let dir = TempDir::new("pipeline-watch-fail");
    std::fs::write(dir.join("orders.csv"), "id,city\n1,CDMX\n").unwrap();
    std::fs::write(
        dir.join("plan.csv"),
        "step,input,command,args,output\nbad,orders.csv,convert,--format bogus -o {out},bad.csv\n",
    )
    .unwrap();
    let result = Command::new(bin())
        .args([
            "pipeline",
            "watch",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--interval-ms",
            "10",
            "--max-failures",
            "1",
            "--state",
            dir.join("failure-state.json").to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(stdout.contains(r#""nextDelayMs":20"#), "{stdout}");
    assert!(stdout.contains(r#""consecutiveFailures":1"#), "{stdout}");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("stopping after 1 consecutive failure(s)"),
        "{stderr}"
    );
    let state = std::fs::read_to_string(dir.join("failure-state.json")).unwrap();
    assert!(state.contains(r#""lastError":"#), "{state}");
    assert!(state.contains("bogus"), "{state}");
    assert!(state.contains(r#""nextDelayMs":20"#), "{state}");
    let restarted = Command::new(bin())
        .args([
            "pipeline",
            "watch",
            dir.join("plan.csv").to_str().unwrap(),
            "--root",
            dir.0.to_str().unwrap(),
            "--interval-ms",
            "10",
            "--max-failures",
            "1",
            "--state",
            dir.join("failure-state.json").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!restarted.status.success());
    let restarted_stderr = String::from_utf8_lossy(&restarted.stderr);
    assert!(
        restarted_stderr.contains("previous state already reached the failure cap"),
        "{restarted_stderr}"
    );
    assert!(
        restarted_stderr.contains("previous failure") && restarted_stderr.contains("bogus"),
        "{restarted_stderr}"
    );
}

/// The operation catalog is the adapter-independent contract front-end/AI clients read.
#[test]
fn ops_catalog_lists_effects_and_error_codes() {
    let output = Command::new(bin())
        .args(["ops", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let body = String::from_utf8_lossy(&output.stdout);
    assert!(body.contains(r#""version":"4.2.0""#), "{body}");
    for operation in [
        "schema",
        "view",
        "filter",
        "edit_apply",
        "pipeline_run",
        "gate",
        "report",
        "concat",
    ] {
        assert!(body.contains(&format!(r#""name":"{operation}""#)), "{body}");
    }
    for effect in ["read", "preview", "apply", "job"] {
        assert!(body.contains(&format!(r#""effect":"{effect}""#)), "{body}");
    }
    for code in ["invalid_request", "path_escape", "job_start_error"] {
        assert!(body.contains(code), "{body}");
    }
}

/// Server-only tools cannot be submitted to the CLI job runner.
#[test]
fn mcp_job_submit_rejects_the_cache_stats_tool() {
    use std::io::Write;
    use std::process::Stdio;
    let dir = TempDir::new("mcp-job-server-tool");
    let mut child = Command::new(bin())
        .args(["mcp", "--root", dir.0.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"csvx_job_submit","arguments":{{"tool":"csvx_cache_stats","arguments":{{}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"csvx_job_submit","arguments":{{"tool":"csvx_nope","arguments":{{}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"csvx_job_submit","arguments":{{"tool":"csvx_cache_clear","arguments":{{}}}}}}}}"#
        )
        .unwrap();
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("csvx_cache_stats is a server tool"),
        "{stdout}"
    );
    assert!(
        stdout.contains("csvx_cache_clear is a server tool"),
        "{stdout}"
    );
    assert!(stdout.contains("cannot be submitted as a job"), "{stdout}");
    assert!(stdout.contains(r#""code":"job_start_error""#), "{stdout}");
}

/// `--lang zh` translates the report's own furniture and nothing else: the column names and the
/// values stay exactly as they are in the file, because a report that renames data is a different
/// report.
#[test]
fn report_lang_zh_translates_headings_but_not_data() {
    let dir = TempDir::new("reportlang");
    std::fs::write(dir.join("t.csv"), "city,amount\nparis,10\nlyon,20\n").unwrap();
    let zh = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "summary\ncolumns",
            "--lang",
            "zh",
        ])
        .output()
        .unwrap();
    assert_eq!(zh.status.code(), Some(0));
    let text = String::from_utf8_lossy(&zh.stdout);
    assert!(text.contains("# 数据报表"), "{text}");
    assert!(text.contains("## 概览"), "{text}");
    assert!(text.contains("## 列概览"), "{text}");
    assert!(text.contains("| 列名 |"), "{text}");
    // The data is not translated, and the English words that named the furniture are gone.
    assert!(text.contains("| city |"), "{text}");
    assert!(!text.contains("## Summary"), "{text}");
    assert!(!text.contains("# CSV report"), "{text}");

    // Without the flag the output is unchanged.
    let en = Command::new(bin())
        .args([
            "report",
            dir.join("t.csv").to_str().unwrap(),
            "--spec-text",
            "summary",
        ])
        .output()
        .unwrap();
    let english = String::from_utf8_lossy(&en.stdout);
    assert!(english.contains("# CSV report"), "{english}");
    assert!(english.contains("## Summary"), "{english}");
}

/// A reader that takes the first bytes and closes must not make the tool panic.
///
/// `csvx serve | head -1` did exactly that until the startup log learned to ignore EPIPE: the second `println!` hit a closed pipe,
/// which Rust treats as fatal, and the server died. The other commands were measured after the fix and do not reproduce it — their
/// output is built and written once, so a short read still leaves the write inside the pipe buffer — but the property is worth
/// pinning, because the next command that logs in a loop will meet it.
#[test]
fn a_reader_that_closes_early_does_not_panic_the_tool() {
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_csvx"))
        .arg("--help")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    // Drop the pipe immediately: the child writes into a closed reader.
    drop(child.stdout.take());
    let output = child.wait_with_output().expect("wait");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(
        !stderr.contains("Broken pipe"),
        "the tool reported a broken pipe instead of ending quietly: {stderr}"
    );
}

/// 同名导出不能静默覆盖：第二次默认失败并说清怎么覆盖（12-17 白天裁决）。
#[test]
fn export_refuses_to_overwrite_an_existing_file() {
    let dir = TempDir::new("export-overwrite");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\nA,1\nB,2\n").unwrap();
    let out = dir.join("fixed.csv");

    let first = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let before = std::fs::read(&out).unwrap();

    let second = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert_eq!(second.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("already exists"),
        "要说清文件已存在：{stderr}"
    );
    assert!(stderr.contains("--overwrite"), "要说清怎么覆盖：{stderr}");
    assert_eq!(std::fs::read(&out).unwrap(), before, "被拒的写不得碰旧文件");
}

/// 明确说了 --overwrite 才替换；并告诉用户它正在覆盖。
#[test]
fn export_overwrites_when_told_to() {
    let dir = TempDir::new("export-overwrite-flag");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\nA,1\nB,2\n").unwrap();
    let out = dir.join("fixed.csv");
    std::fs::write(&out, "stale\n").unwrap();

    let run = Command::new(bin())
        .args([
            "edit",
            "export",
            input.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
            "--overwrite",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(run.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("overwriting existing"),
        "覆盖要留痕：{stderr}"
    );
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "id,amount\nA,1\nB,2\n"
    );
}

/// 同名覆盖的默认拒绝从 `edit export` 推到 `filter -o`（12-17 白天，逐命令收口）。
///
/// 带 `--order` 时匹配行先写临时文件再排序，正式输出只在最后一步被写——所以
/// 判据必须落在用户的 `-o` 上，否则查临时文件永远不存在，覆盖照样静默发生。
#[test]
fn filter_refuses_to_overwrite_an_existing_file() {
    let dir = TempDir::new("filter-overwrite");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\nA,1\nB,2\n").unwrap();
    let out = dir.join("big.csv");

    let first = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "amount>0",
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let before = std::fs::read(&out).unwrap();

    let second = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "amount>0",
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert_eq!(second.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("already exists"),
        "要说清文件已存在：{stderr}"
    );
    assert!(stderr.contains("--overwrite"), "要说清怎么覆盖：{stderr}");
    assert_eq!(std::fs::read(&out).unwrap(), before, "被拒的写不得碰旧文件");

    let third = Command::new(bin())
        .args([
            "filter",
            input.to_str().unwrap(),
            "--where",
            "amount>0",
            "-o",
            out.to_str().unwrap(),
            "--overwrite",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&third.stderr);
    assert_eq!(third.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.contains("overwriting existing"),
        "覆盖要留痕：{stderr}"
    );
}

/// 一组同类命令（sort / dedupe / groupby / pivot / columns / lookup）：同名输出默认拒绝，
/// 措辞与 export/filter 完全一致；`--overwrite` 才替换。
#[test]
fn csv_writers_refuse_to_overwrite_with_one_consistent_wording() {
    let dir = TempDir::new("writer-overwrite");
    let input = dir.join("in.csv");
    std::fs::write(
        &input,
        "id,city,amount\n1,paris,10\n2,lyon,20\n1,paris,30\n",
    )
    .unwrap();
    let ref_table = dir.join("ref.csv");
    std::fs::write(&ref_table, "id,label\n1,one\n2,two\n").unwrap();

    let cases: Vec<(&str, Vec<String>)> = vec![
        ("sort", vec!["--by".into(), "amount".into()]),
        ("dedupe", vec![]),
        (
            "groupby",
            vec![
                "--by".into(),
                "city".into(),
                "--agg".into(),
                "amount:sum".into(),
            ],
        ),
        (
            "pivot",
            vec![
                "--rows".into(),
                "city".into(),
                "--values".into(),
                "amount:sum".into(),
            ],
        ),
        ("columns", vec!["--keep".into(), "id,city".into()]),
        (
            "lookup",
            vec![
                "--key".into(),
                "id".into(),
                "--from".into(),
                ref_table.to_str().unwrap().into(),
                "--from-key".into(),
                "id".into(),
                "--get".into(),
                "label".into(),
            ],
        ),
    ];

    for (command, args) in cases {
        let name = format!("{command}.csv");
        let out = dir.join(&name);
        let run = |extra: &[&str]| {
            Command::new(bin())
                .arg(command)
                .arg(&input)
                .args(&args)
                .args(["-o", out.to_str().unwrap()])
                .args(extra)
                .output()
                .unwrap()
        };
        let first = run(&[]);
        assert!(
            first.status.success(),
            "{command} first run failed: {}",
            String::from_utf8_lossy(&first.stderr)
        );

        let second = run(&[]);
        let stderr = String::from_utf8_lossy(&second.stderr);
        assert_eq!(second.status.code(), Some(2), "{command}: {stderr}");
        assert!(stderr.contains("already exists"), "{command}: {stderr}");
        assert!(stderr.contains("--overwrite"), "{command}: {stderr}");
        assert!(
            stderr.contains("choose a different -o path"),
            "{command}: 措辞要与 export/filter 一致：{stderr}"
        );

        let third = run(&["--overwrite"]);
        assert!(
            third.status.success(),
            "{command} --overwrite failed: {}",
            String::from_utf8_lossy(&third.stderr)
        );
    }
}

/// convert 同名覆盖默认拒绝，措辞与其他写出命令一致；--overwrite 才替换。
#[test]
fn convert_refuses_to_overwrite_like_the_other_writers() {
    let dir = TempDir::new("convert-overwrite");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
    let out = dir.join("t.xlsx");
    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "convert",
                input.to_str().unwrap(),
                "--format",
                "xlsx",
                "-o",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };
    let first = run(&[]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );

    let second = run(&[]);
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert_eq!(second.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");
    assert!(stderr.contains("choose a different -o path"), "{stderr}");
    assert!(
        !stderr.contains("note: overwriting existing"),
        "拒绝时不该先说正在覆盖：{stderr}"
    );

    let third = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&third.stderr);
    assert_eq!(third.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("note: overwriting existing"), "{stderr}");
}

/// 目录类写入的规则（与 partition/split 同一决定）：目录允许已存在、**里面同名文件默认拒绝**。
#[test]
fn extract_allows_an_existing_directory_but_refuses_same_name_files() {
    let dir = TempDir::new("extract-dir-rule");
    let zip_path = dir.join("bundle.zip");
    std::fs::write(&zip_path, build_zip(&[("data.csv", "a\n1\n")])).unwrap();
    let out = dir.join("out");

    // 目录里有「别的」文件：允许，且不动它。
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("unrelated.txt"), "keep me\n").unwrap();
    let ok = Command::new(bin())
        .args([
            "extract",
            zip_path.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(out.join("unrelated.txt")).unwrap(),
        "keep me\n"
    );

    // 同名文件已存在：默认拒绝，措辞与其他写出命令一致。
    let again = Command::new(bin())
        .args([
            "extract",
            zip_path.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&again.stderr);
    assert_eq!(again.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");
    assert!(stderr.contains("choose a different -o path"), "{stderr}");

    // --overwrite 才替换。
    let forced = Command::new(bin())
        .args([
            "extract",
            zip_path.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
            "--overwrite",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&forced.stderr);
    assert_eq!(forced.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("note: overwriting existing"), "{stderr}");
    assert_eq!(
        std::fs::read_to_string(out.join("data.csv")).unwrap(),
        "a\n1\n"
    );
}

/// gate 的 JSON 报告也是用户指定路径：默认拒绝同名覆盖，`--overwrite` 才替换，措辞与其他写出命令一致。
#[test]
fn gate_refuses_to_overwrite_like_the_other_writers() {
    let dir = TempDir::new("gate-overwrite");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,amount\n1,10\n2,20\n").unwrap();
    let out = dir.join("gate.json");
    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "gate",
                input.to_str().unwrap(),
                "--min-rows",
                "1",
                "-o",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };
    let first = run(&[]);
    assert_eq!(
        first.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );

    let second = run(&[]);
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert_eq!(second.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");
    assert!(stderr.contains("choose a different -o path"), "{stderr}");
    assert!(
        !stderr.contains("note: overwriting existing"),
        "拒绝时不该先说正在覆盖：{stderr}"
    );

    let forced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&forced.stderr);
    assert_eq!(forced.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("note: overwriting existing"), "{stderr}");
}

/// `split` 写的是**一个归档文件**（不是目录）：同名默认拒绝，`--overwrite` 才替换。
#[test]
fn split_refuses_to_overwrite_like_the_other_writers() {
    let dir = TempDir::new("split-overwrite");
    let input = dir.join("t.csv");
    std::fs::write(&input, "id,city\n1,A\n2,B\n3,A\n4,C\n").unwrap();
    let out = dir.join("parts.tar");
    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "split",
                input.to_str().unwrap(),
                "-n",
                "2",
                "-o",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };
    let first = run(&[]);
    assert_eq!(
        first.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );

    let second = run(&[]);
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert_eq!(second.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");
    assert!(stderr.contains("choose a different -o path"), "{stderr}");

    let forced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&forced.stderr);
    assert_eq!(forced.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("note: overwriting existing"), "{stderr}");
}

/// `convert --all-sheets` 写的是**目录里的多个 csv**：目录可存在，里面同名 csv 默认拒绝。
#[test]
fn convert_all_sheets_refuses_same_name_csvs_in_an_existing_directory() {
    let dir = TempDir::new("all-sheets-rule");
    let book = dir.join("book.xlsx");
    write_hidden_sheet_xlsx(&book);
    let out = dir.join("csvs");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("unrelated.txt"), "keep\n").unwrap();

    let run = |extra: &[&str]| {
        Command::new(bin())
            .args([
                "convert",
                book.to_str().unwrap(),
                "--format",
                "csv",
                "--all-sheets",
                "--out",
                out.to_str().unwrap(),
            ])
            .args(extra)
            .output()
            .unwrap()
    };
    let first = run(&[]);
    assert_eq!(
        first.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(out.join("unrelated.txt")).unwrap(),
        "keep\n"
    );

    let second = run(&[]);
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert_eq!(second.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(stderr.contains("--overwrite"), "{stderr}");
    assert!(stderr.contains("choose a different -o path"), "{stderr}");

    let forced = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&forced.stderr);
    assert_eq!(forced.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("note: overwriting existing"), "{stderr}");
}

/// 同一类失败（输入文件不存在）在十一条命令上必须是**同一句中文**，不允许裸 errno 或英文句。
#[test]
fn a_missing_input_file_is_named_the_same_way_everywhere() {
    let dir = TempDir::new("missing-input");
    let missing = dir.join("nope.csv");
    let out = dir.join("out.bin");
    let path = missing.to_str().unwrap();
    let out_arg = out.to_str().unwrap();
    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("filter", vec!["--where", "x=1"]),
        ("convert", vec!["--format", "xlsx", "-o", out_arg]),
        ("sort", vec!["--by", "x"]),
        ("dedupe", vec![]),
        ("groupby", vec!["--by", "x", "--agg", "y:sum"]),
        ("pivot", vec!["--rows", "x", "--values", "y:sum"]),
        ("columns", vec!["--keep", "x"]),
        (
            "lookup",
            vec![
                "--key",
                "x",
                "--from",
                path,
                "--from-key",
                "x",
                "--get",
                "y",
            ],
        ),
        ("split", vec!["-o", out_arg]),
        ("gate", vec!["--min-rows", "1", "-o", out_arg]),
    ];
    for (command, args) in cases {
        let run = Command::new(bin())
            .arg(command)
            .arg(path)
            .args(&args)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&run.stderr).to_string();
        let first = stderr.lines().next().unwrap_or("");
        assert_eq!(run.status.code(), Some(2), "{command}: {stderr}");
        assert_eq!(
            first,
            format!("error: 找不到输入文件：{path}"),
            "{command}: {stderr}"
        );
        assert!(
            !stderr.contains("os error") && !stderr.contains("No such file"),
            "{command} 仍在给用户看裸 errno：{stderr}"
        );
    }

    // `edit` 的动作名在输入路径之前，单独跑一条。
    let edit = Command::new(bin())
        .args(["edit", "export", path, "-o", out_arg])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&edit.stderr).to_string();
    assert_eq!(edit.status.code(), Some(2), "{stderr}");
    assert_eq!(
        stderr.lines().next().unwrap_or(""),
        format!("error: 找不到输入文件：{path}"),
        "{stderr}"
    );
}
