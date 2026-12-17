use crate::{
    human_bytes, out_path_or_default, parse_delimiter, parse_format, parse_size,
    print_command_help, refuse_existing_output, run_split_and_wait, spawn_reporter, Parser,
};
use csvx_core::partition::{run_partition, PartitionConfig};
use csvx_core::types::{CompressFormat, SplitConfig};
use std::path::PathBuf;
use std::sync::mpsc;

pub(crate) fn cmd_split(args: &[String]) -> i32 {
    let mut p = Parser::new(args);
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    // 单文件归档：同名默认拒绝，明确 `--overwrite` 才替换（与其余写出命令同一句措辞）。
    let mut overwrite = false;
    let mut splits = 10usize;
    let mut by_size: Option<u64> = None;
    let mut by_column: Option<String> = None;
    let mut format = CompressFormat::Zstd;
    let mut level = 3;
    let mut columns: Option<String> = None;
    let mut columns_file: Option<PathBuf> = None;
    let mut sort: Option<String> = None;
    let mut desc = false;
    let mut delim = "auto".to_string();
    let mut buf_mb = 64usize;
    let mut threads = 1usize;
    let mut quiet = false;

    while let Some(arg) = p.next() {
        let res: Result<(), String> = (|| {
            match arg.as_str() {
                "--overwrite" => overwrite = true,
                "-o" | "--out" => out = Some(PathBuf::from(p.value("--out")?)),
                "-n" | "--splits" => {
                    splits = p
                        .value("--splits")?
                        .parse()
                        .map_err(|_| "--splits must be a number".to_string())?
                }
                "-f" | "--format" => format = parse_format(&p.value("--format")?)?,
                "-l" | "--level" => {
                    level = p
                        .value("--level")?
                        .parse()
                        .map_err(|_| "--level must be a number".to_string())?
                }
                "--by-size" => by_size = Some(parse_size(&p.value("--by-size")?)?),
                "--by-column" => by_column = Some(p.value("--by-column")?),
                "--columns" => columns = Some(p.value("--columns")?),
                "--columns-file" => columns_file = Some(PathBuf::from(p.value("--columns-file")?)),
                "--sort" => sort = Some(p.value("--sort")?),
                "--desc" => desc = true,
                "-d" | "--delim" => delim = p.value("--delim")?,
                "-t" | "--threads" => {
                    threads = p
                        .value("--threads")?
                        .parse()
                        .map_err(|_| "--threads must be a number".to_string())?
                }
                "--buf-mb" => {
                    buf_mb = p
                        .value("--buf-mb")?
                        .parse()
                        .map_err(|_| "--buf-mb must be a number".to_string())?
                }
                "-q" | "--quiet" => quiet = true,
                "-h" | "--help" => {
                    print_command_help("split");
                    return Err(String::new());
                }
                other if other.starts_with('-') => return Err(format!("unknown option: {other}")),
                other => {
                    if input.is_some() {
                        return Err(format!("unexpected argument: {other}"));
                    }
                    input = Some(PathBuf::from(other));
                }
            }
            Ok(())
        })();
        if let Err(e) = res {
            if e.is_empty() {
                return 0;
            }
            eprintln!("error: {e}");
            return 2;
        }
    }

    let Some(input) = input else {
        eprintln!("error: split needs an <input> path");
        return 2;
    };
    if by_column.is_some() && by_size.is_some() {
        eprintln!("error: --by-column and --by-size are mutually exclusive");
        return 2;
    }
    if !input.exists() {
        eprintln!("error: input not found: {}", input.display());
        return 1;
    }

    // Materialise --columns into the temp file the core expects.
    let mut temp_columns: Option<PathBuf> = None;
    if columns.is_some() && columns_file.is_some() {
        eprintln!("error: use either --columns or --columns-file");
        return 2;
    }
    if let Some(list) = columns {
        // Unique per invocation: two concurrent runs in one process (tests) were
        // overwriting each other's column list.
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path =
            std::env::temp_dir().join(format!("csvs_cols_{}_{}.txt", std::process::id(), unique));
        let text = list
            .split(',')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n");
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("error: cannot write columns file: {e}");
            return 1;
        }
        columns_file = Some(path.clone());
        temp_columns = Some(path);
    }

    let delimiter = match parse_delimiter(&delim, &input) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };

    if let Some(column) = by_column {
        if let Some(p) = temp_columns {
            std::fs::remove_file(p).ok();
        }
        if !quiet {
            eprintln!("partitioning {} by column '{}'", input.display(), column);
        }
        // `--by-column` 走的是 partition 引擎，但这里没经过 `partition` 命令的拒绝点；
        // 单文件归档的规则在这一层也要成立。
        let expected = match &out {
            Some(path) => path.clone(),
            None => match out_path_or_default(&input, &column, format) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("error: {e}");
                    return 2;
                }
            },
        };
        if let Err(code) = refuse_existing_output(&expected, overwrite) {
            return code;
        }
        let config = PartitionConfig {
            input,
            output: out,
            column,
            compress_format: format,
            compress_level: level,
            buf_mb,
            delimiter,
            max_partitions: 512,
        };
        let (tx, rx) = mpsc::channel();
        let reporter = spawn_reporter("partition", rx, quiet);
        run_partition(config, tx);
        return match reporter
            .join()
            .map_err(|_| "reporter thread panicked".to_string())
        {
            Ok(Ok(path)) => {
                if !quiet {
                    println!("✓ wrote {}", path.display());
                }
                0
            }
            // The reporter already printed the reason with the standard shape.
            Ok(Err(_)) => 1,
            Err(_) => 1,
        };
    }

    if !quiet {
        match by_size {
            Some(bytes) => eprintln!(
                "splitting {} → target {} per chunk",
                input.display(),
                human_bytes(bytes)
            ),
            None => eprintln!("splitting {} → {} chunk(s)", input.display(), splits),
        }
    }

    // 默认输出名与 core 的规则保持一致：`<stem>_split.<zip|tar>`。
    let expected = match &out {
        Some(path) => path.clone(),
        None => {
            let stem = input
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "output".to_string());
            let ext = if format == CompressFormat::Zip {
                "zip"
            } else {
                "tar"
            };
            input.with_file_name(format!("{stem}_split.{ext}"))
        }
    };
    if let Err(code) = refuse_existing_output(&expected, overwrite) {
        return code;
    }
    let config = SplitConfig {
        input: input.clone(),
        output: out,
        splits,
        max_bytes: by_size,
        compress_format: format,
        compress_level: level,
        buf_mb,
        columns_file,
        delimiter,
        sort_column: sort,
        sort_descending: desc,
    };

    let result = run_split_and_wait(config, threads.max(1), quiet);
    if let Some(p) = temp_columns {
        std::fs::remove_file(p).ok();
    }

    match result {
        Ok(path) => {
            if !quiet {
                println!("✓ wrote {}", path.display());
            }
            0
        }
        Err(_) => 1, // the reporter already printed the reason
    }
}
