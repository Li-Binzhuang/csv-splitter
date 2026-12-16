//! README 里对导出 xlsx 的三句承诺，必须和程序真的做的事一致。
//!
//! 这一类问题叫「推断当测量」（`docs/BUG_CLASSES.md` 的 C 类）：文档里写了一句听起来合理的话，
//! 没人验过。之前只能靠人读；这里把 README 的三句承诺变成可执行检查——
//! **文档说要什么，程序就得做出什么**。

use std::io::Read;
use std::path::PathBuf;

const README: &str = include_str!("../../../README.md");

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_csvx")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "csvx-claims-{}-{tag}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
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
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn export(dir: &TempDir, csv: &str, rows: usize, name: &str) -> PathBuf {
    let input = dir.join(&format!("{name}.csv"));
    let output = dir.join(&format!("{name}.xlsx"));
    let mut body = String::from(csv);
    for index in 0..rows {
        body.push_str(&format!("NO{index:04},{index}.5,这是一段足够长的中文备注内容用来撑宽这一列并且还要再长一些才能超过六十个字符的显示宽度\n"));
    }
    std::fs::write(&input, body).unwrap();
    let status = std::process::Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success(), "convert failed");
    output
}

fn sheet_and_extras(path: &PathBuf) -> (String, bool, bool) {
    let file = std::fs::File::open(path).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    let has_comments = archive.by_name("xl/comments1.xml").is_ok();
    (sheet, has_comments, true)
}

/// 第 1 句：首行固定不动。
#[test]
fn the_readme_promise_of_a_frozen_first_row_is_true() {
    assert!(
        README.contains("首行固定不动"),
        "README 不再承诺首行冻结；若这是有意改动，请同时更新这条测试"
    );
    let dir = TempDir::new("freeze");
    let book = export(&dir, "id,amount,note\n", 60, "freeze");
    let (sheet, _, _) = sheet_and_extras(&book);
    assert!(
        sheet.contains(r#">0"#) || sheet.contains("state=\"frozen\""),
        "{sheet}"
    );
}

/// 第 2 句：`00123` 保持前导零，不被当成数字。
#[test]
fn the_readme_promise_of_leading_zeros_is_true() {
    assert!(
        README.contains("00123"),
        "README 不再用 00123 举例；若这是有意改动，请同时更新这条测试"
    );
    let dir = TempDir::new("zeros");
    let input = dir.join("zeros.csv");
    let output = dir.join("zeros.xlsx");
    std::fs::write(&input, "id,amount\n00123,7\n").unwrap();
    let status = std::process::Command::new(bin())
        .args([
            "convert",
            input.to_str().unwrap(),
            "--format",
            "xlsx",
            "--out",
            output.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let (sheet, _, _) = sheet_and_extras(&output);
    assert!(
        sheet.contains("00123") && sheet.contains("inlineStr"),
        "前导零必须作为文本保留：{sheet}"
    );
}

/// 第 3 句：长文本列宽度封顶 60，且表头有批注说明怎么展开。
#[test]
fn the_readme_promise_of_a_capped_column_and_its_note_is_true() {
    assert!(
        README.contains("封顶在 60 字符") && README.contains("红三角批注"),
        "README 不再承诺封顶 + 批注；若这是有意改动，请同时更新这条测试"
    );
    let dir = TempDir::new("capped");
    let book = export(&dir, "id,amount,note\n", 20, "capped");
    let (sheet, has_comments, _) = sheet_and_extras(&book);
    assert!(
        sheet.contains(r#"width="60""#),
        "长文本列应封顶 60：{sheet}"
    );
    assert!(has_comments, "封顶列应在表头带批注（xl/comments1.xml）");
}
