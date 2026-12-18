//! `csvx app` — the no-terminal entry: pick a folder, open the viewer on it.
//!
//! The folder chooser is the first screen (the OS one, before a browser exists), and after it the
//! browser opens the selected folder. There is intentionally no `--root`, no port argument and no
//! path prompt: the person who needs this command does not know those words, and asking would put
//! the product back behind the terminal.

use crate::commands::serve::discover_web;
use crate::serve::{self, ServerConfig};
use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

const FOLDER_PROMPT: &str = "选择要打开的数据文件夹";

/// Where `csvx app` remembers the last folder. One line, one path: readable and deletable.
fn config_path() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("CSVX_APP_CONFIG") {
        return Some(PathBuf::from(explicit));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".csvx").join("app-folder"))
}

fn remembered_folder() -> Option<PathBuf> {
    let path = config_path()?;
    let text = std::fs::read_to_string(path).ok()?;
    let saved = text.lines().next()?.trim();
    if saved.is_empty() {
        return None;
    }
    let dir = PathBuf::from(saved).canonicalize().ok()?;
    dir.is_dir().then_some(dir)
}

pub(crate) fn remember_folder(dir: &Path) -> Result<(), String> {
    let Some(path) = config_path() else {
        return Err("没有找到保存位置：这次选择只在本次运行有效。".to_string());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("记不住这个文件夹：{e}；这次仍会打开它。"))?;
    }
    let mut file = std::fs::File::create(&path)
        .map_err(|e| format!("记不住这个文件夹：{e}；这次仍会打开它。"))?;
    writeln!(file, "{}", dir.display())
        .map_err(|e| format!("记不住这个文件夹：{e}；这次仍会打开它。"))
}

fn native_folder_prompt() -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    {
        let script = format!("POSIX path of (choose folder with prompt \"{FOLDER_PROMPT}\")");
        let output = Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|_| {
                "这台电脑打不开文件夹选择窗口：可以先把表格放进当前文件夹，再运行一次。".to_string()
            })?;
        if !output.status.success() {
            return Err("没有选出文件夹：再运行一次，选一个装着表格的文件夹。".to_string());
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return canonical_dir(&text);
    }
    #[cfg(target_os = "linux")]
    {
        let output = Command::new("zenity")
            .args(["--file-selection", "--directory", "--title", FOLDER_PROMPT])
            .output()
            .or_else(|_| {
                Command::new("kdialog")
                    .args(["--getexistingdirectory", ".", FOLDER_PROMPT])
                    .output()
            })
            .map_err(|_| {
                "这台电脑打不开文件夹选择窗口：可以先把表格放进当前文件夹，再运行一次。".to_string()
            })?;
        if !output.status.success() {
            return Err("没有选出文件夹：再运行一次，选一个装着表格的文件夹。".to_string());
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return canonical_dir(&text);
    }
    #[cfg(target_os = "windows")]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description='选择要打开的数据文件夹'; if($d.ShowDialog() -eq 'OK'){ $d.SelectedPath }";
        let output = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", script])
            .output()
            .map_err(|_| {
                "这台电脑打不开文件夹选择窗口：可以先把表格放进当前文件夹，再运行一次。".to_string()
            })?;
        if !output.status.success() {
            return Err("没有选出文件夹：再运行一次，选一个装着表格的文件夹。".to_string());
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return canonical_dir(&text);
    }
    #[allow(unreachable_code)]
    Err("这台电脑没有图形文件夹选择器：可以先把表格放进当前文件夹，再运行一次。".to_string())
}

pub(crate) fn choose_folder() -> Result<PathBuf, String> {
    // Automation and tests need to get past a native dialog; ordinary users never set this.
    if let Some(dir) = std::env::var_os("CSVX_APP_DIR") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            if let Err(message) = remember_folder(&path) {
                eprintln!("warning: {message}");
            }
            return Ok(path);
        }
        return Err("选中的文件夹不存在：重新运行，选一个装着表格的文件夹。".to_string());
    }
    let chosen = native_folder_prompt()?;
    if let Err(message) = remember_folder(&chosen) {
        eprintln!("warning: {message}");
    }
    Ok(chosen)
}

/// The browser's 「换文件夹」 uses this: it must ask again, even when this process
/// inherited CSVX_APP_DIR from a launcher.
pub(crate) fn choose_folder_for_switch() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("CSVX_APP_SWITCH_DIR") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            remember_folder(&path)?;
            return Ok(path);
        }
        return Err("选中的文件夹不存在：重新选一个装着表格的文件夹。".to_string());
    }
    let chosen = native_folder_prompt()?;
    remember_folder(&chosen)?;
    Ok(chosen)
}

fn canonical_dir(text: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(text);
    let canonical = path
        .canonicalize()
        .map_err(|_| "选中的文件夹不存在：重新运行，选一个装着表格的文件夹。".to_string())?;
    if !canonical.is_dir() {
        return Err("选中的不是一个文件夹：重新运行，选一个装着表格的文件夹。".to_string());
    }
    Ok(canonical)
}

pub(crate) fn free_port() -> Result<u16, String> {
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|listener| listener.local_addr().map(|addr| addr.port()))
        .map_err(|_| "没有空闲的本地网络入口：关掉一些程序，或重启电脑后再试。".to_string())
}

pub(crate) fn cmd_app(args: &[String]) -> i32 {
    if args
        .iter()
        .any(|arg| arg == "-h" || arg == "--help" || arg == "help")
    {
        crate::print_command_help("app");
        return 0;
    }
    if let Some(unknown) = args.iter().find(|arg| arg.starts_with('-')) {
        eprintln!("error: app takes no options, but got {unknown}");
        return 2;
    }
    let remembered = remembered_folder();
    let root = if std::env::var_os("CSVX_APP_DIR").is_some() {
        match choose_folder() {
            Ok(root) => root,
            Err(message) => {
                eprintln!("error: {message}");
                return 2;
            }
        }
    } else if let Some(root) = remembered {
        // No dialog on the second run: the remembered folder is still there.
        root
    } else {
        match choose_folder() {
            Ok(root) => root,
            Err(message) => {
                eprintln!("error: {message}");
                return 2;
            }
        }
    };
    // The HTTP layer uses this to expose 「换文件夹」 only in the app entry, and to spawn
    // the replacement app with the same remembered-folder file.
    std::env::set_var("CSVX_APP_MODE", "1");
    if let Some(config) = config_path() {
        std::env::set_var("CSVX_APP_CONFIG", config);
    }
    let fixed_port = std::env::var("CSVX_APP_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok());
    let open = std::env::var("CSVX_APP_NO_OPEN").ok().as_deref() != Some("1");
    if open {
        println!("正在打开浏览器…");
    }
    let web = discover_web();
    let mut attempts = 0;
    loop {
        attempts += 1;
        if attempts > 4 {
            break;
        }
        let port = match fixed_port {
            Some(port) => port,
            None => match free_port() {
                Ok(port) => port,
                Err(message) => {
                    eprintln!("error: {message}");
                    return 1;
                }
            },
        };
        match serve::run(ServerConfig {
            addr: format!("127.0.0.1:{port}"),
            root: root.clone(),
            open,
            web: web.clone(),
            quiet: true,
        }) {
            Ok(()) => return 0,
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => continue,
            Err(e) => {
                eprintln!("error: 打不开工作台：{e}");
                return 1;
            }
        }
    }
    eprintln!("error: 没有空闲的本地网络入口：关掉一些程序，或重启电脑后再试。");
    1
}
