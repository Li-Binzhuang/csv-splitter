use crate::{print_command_help, refuse_existing_output, report_failure, spawn_reporter, Parser};
use csvx_core::decompress::decompress_file;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

pub(crate) fn cmd_extract(args: &[String]) -> i32 {
    let mut p = Parser::new(args);
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    // 目录类写入的规则（与 partition/split 同一决定）：目录可以已存在，
    // **里面同名文件默认拒绝**，明确 `--overwrite` 才替换。
    let mut overwrite = false;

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
            "-h" | "--help" => {
                print_command_help("extract");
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
        eprintln!("error: extract needs an <input> path");
        return 2;
    };
    let out = out.unwrap_or_else(|| {
        input.parent().unwrap_or(Path::new(".")).join(format!(
            "{}_extracted",
            input
                .file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default()
        ))
    });
    // 先解到临时目录：这样可以在**动正式目录之前**逐文件判断同名冲突，
    // 目录本身允许已存在（目录是容器），冲突只在文件一级成立。
    let staging = match csvx_core::tempdir::TempDir::new("extract") {
        Ok(dir) => dir,
        Err(e) => return report_failure("extract", e.to_string()),
    };
    let (tx, rx) = mpsc::channel();
    let reporter = spawn_reporter("extract", rx, true);
    let result = decompress_file(&input, staging.path(), &tx);
    drop(tx);
    reporter.join().ok();

    let files = match result {
        Ok(files) => files,
        Err(e) => return report_failure("extract", e),
    };
    let staging_root = staging.path().to_path_buf();
    let mut planned: Vec<(PathBuf, PathBuf)> = Vec::new();
    for file in &files {
        let rel = match file.strip_prefix(&staging_root) {
            Ok(rel) => rel.to_path_buf(),
            Err(_) => file.clone(),
        };
        let target = out.join(&rel);
        if let Err(code) = refuse_existing_output(&target, overwrite) {
            return code;
        }
        planned.push((file.clone(), target));
    }
    if let Err(e) = std::fs::create_dir_all(&out) {
        eprintln!("error: cannot create {}: {e}", out.display());
        return 1;
    }
    for (from, to) in &planned {
        if let Some(parent) = to.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                eprintln!("error: cannot create {}: {e}", parent.display());
                return 1;
            }
        }
        if let Err(e) = std::fs::rename(from, to) {
            // 跨设备时 rename 会失败：退回到「复制 + 删临时」。
            if let Err(e2) = std::fs::copy(from, to) {
                eprintln!(
                    "error: cannot write {}: {e2} (rename said {e})",
                    to.display()
                );
                return 1;
            }
        }
    }
    println!("✓ extracted {} file(s) → {}", planned.len(), out.display());
    for (_from, to) in &planned {
        println!("    {}", to.display());
    }
    0
}
