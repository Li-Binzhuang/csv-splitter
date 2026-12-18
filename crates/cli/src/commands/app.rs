//! `csvx app` — the no-terminal entry: pick a folder, open the viewer on it.
//!
//! The folder chooser is the first screen (the OS one, before a browser exists), and after it the
//! browser opens the selected folder. There is intentionally no `--root`, no port argument and no
//! path prompt: the person who needs this command does not know those words, and asking would put
//! the product back behind the terminal.

use crate::commands::serve::discover_web;
use crate::serve::{self, ServerConfig};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;

const FOLDER_PROMPT: &str = "选择要打开的数据文件夹";

fn choose_folder() -> Result<PathBuf, String> {
    // Automation and tests need to get past a native dialog; ordinary users never set this.
    if let Some(dir) = std::env::var_os("CSVX_APP_DIR") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            return Ok(path);
        }
        return Err("选中的文件夹不存在：重新运行，选一个装着表格的文件夹。".to_string());
    }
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

fn free_port() -> Result<u16, String> {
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
    let root = match choose_folder() {
        Ok(root) => root,
        Err(message) => {
            eprintln!("error: {message}");
            return 2;
        }
    };
    println!("正在打开浏览器…");
    let web = discover_web();
    for _ in 0..4 {
        let port = match free_port() {
            Ok(port) => port,
            Err(message) => {
                eprintln!("error: {message}");
                return 1;
            }
        };
        match serve::run(ServerConfig {
            addr: format!("127.0.0.1:{port}"),
            root: root.clone(),
            open: true,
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
