//! Failures in words a person can act on.
//!
//! A file tool meets three write failures that have different fixes: no permission, no
//! space, and a file another program holds open. Printing the OS error (`os error 13`) is
//! accurate and useless — and in this product the reader chose a folder in a menu, so the
//! message can name that folder and the thing to change.

use std::io;
use std::path::Path;

/// One sentence naming the file and the fix, falling back to the raw error only when the
/// kind is not one a person can act on.
pub fn write_failure(path: &Path, error: &io::Error) -> String {
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    match error.kind() {
        io::ErrorKind::PermissionDenied => format!(
            "没有写入权限：{name} 所在的目录不允许写入。换一个保存位置，或让这个目录可写后再试"
        ),
        io::ErrorKind::StorageFull => {
            format!("磁盘空间不足，{name} 没写完。清理一些空间，或换个磁盘保存")
        }
        io::ErrorKind::ResourceBusy => {
            format!("{name} 正被其它程序占用。先关掉打开它的程序（Excel 等），再重试")
        }
        // Anything else is a refusal, not a write that went wrong: "写入 X 失败：more than 5
        // distinct rows" said the file was the problem when the limit was. Keep the message
        // the caller wrote, so it can be read (and translated) on its own.
        _ => error.to_string(),
    }
}
