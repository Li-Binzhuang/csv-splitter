//! Local HTTP API: the backend half of a front-end/back-end split.
//!
//! A browser cannot page through a 10 GB file, but it can ask for "rows 4,300,000
//! to 4,300,040" — which is what the sparse index makes cheap. This server is
//! deliberately small and dependency-free: GET + query string in, JSON out,
//! bound to loopback, restricted to one directory tree.
//!
//! Endpoints (all read-only):
//!   GET /                          (built-in HTML viewer, no build step)
//!   GET  /edit?path=REL                            (pending edits, or the edited window)
//!   POST /edit?path=REL&action=set&row=N&col=C&value=V   (record an edit)
//!   POST /edit?path=REL&action=undo                (undo the last edit)
//!   POST /edit?path=REL&action=export&out=DEST     (materialise into a CSV job)
//!   GET /health
//!   GET /meta?path=REL
//!   GET /rows?path=REL&start=N&count=M
//!   GET /rows?path=REL&sql=SELECT...&start=N&count=M   (window over a query)
//!   GET /stats?path=REL&sample=N
//!   GET /filter?path=REL&where=col=value&limit=N
//!   GET /search?path=REL&q=text&columns=a,b&limit=N
//!   GET /analyze?path=REL&distinctCap=N
//!   GET /groupby?path=REL&by=city&agg=amount:sum,amount:count&order=sum_amount
//!   GET /files?dir=REL&ext=csv,tsv&limit=N
//!   GET /download?path=REL                         (raw bytes, as attachment)
//!   GET /export?path=REL&sql=...&limit=N           (query result as CSV text)
//!   GET /export?path=REL&where=a=1|b>2             (filtered, kept as CSV)
//!   GET /export?path=REL&archive=zip&parts=50      (volumes packed as one zip)
//!   POST /sort?path=REL&by=col&desc=1&out=DEST     -> {"job":"..."}
//!   GET /query?path=REL&sql=SELECT...&limit=N
//!
//! Write endpoints return a job id instead of blocking:
//!   POST /split?path=REL&splits=N&format=zst&out=REL   -> {"job":"..."}
//!   POST /merge?path=REL&out=REL                        -> {"job":"..."}
//!   POST /warm?path=REL&sql=...                       -> {"job":"..."}
//!   GET  /job?id=...    (poll)      GET /jobs  (list)

use csvx_core::cache::ResultCache;
use csvx_core::dedupe;
use csvx_core::engine;
use csvx_core::filter::{self, FilterSpec};
use csvx_core::groupby;
use csvx_core::jobs::JobRegistry;
use csvx_core::listing;
use csvx_core::merge::merge_archive_expecting;
use csvx_core::ops::{EditApplyRequest, ViewRequest};
use csvx_core::partition;
use csvx_core::preview::compute_column_stats;
use csvx_core::profile;
use csvx_core::search::SearchSpec;
use csvx_core::splitter::run_split_threads;
use csvx_core::sql;
use csvx_core::viewer::WindowViewer;
use csvx_core::workbook::{self, ColumnSource, Journal, Op};
use csvx_core::{CompressFormat, Delimiter, ProgressEvent, SplitConfig};
use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const MAX_ROWS_PER_REQUEST: u64 = 2_000;
const MAX_SAMPLE: usize = 200_000;
/// Largest window `/export` will copy, and therefore the largest volume `archive=zip`
/// packs. It used to be a literal 100,000 in both places, which made "every volume is
/// 100,000 rows" a property of the server rather than a choice: a 5M-row sheet had to
/// arrive as 50 files with no way to ask for fewer. 500,000 keeps a volume inside one
/// comfortable read while still cutting that sheet into ten files.
const MAX_VOLUME_ROWS: usize = 500_000;

/// `serve --check` — verify the configuration without starting the service.
///
/// Deployment needs one command that answers "can this box run me?": root readable,
/// port bindable, version printed. It exits non-zero so a systemd `ExecStartPre` or a
/// deploy script can gate on it.
pub fn check(addr: &str, root: &Path) -> i32 {
    let mut failures = 0;
    let mut line = |ok: bool, label: &str, detail: String| {
        if !ok {
            failures += 1;
        }
        println!(
            "  {}   {label:<22} {detail}",
            if ok { "ok  " } else { "FAIL" }
        );
    };

    line(
        true,
        "version",
        format!("{} ({})", env!("CARGO_PKG_VERSION"), std::env::consts::OS),
    );

    let canonical = match root.canonicalize() {
        Ok(path) if path.is_dir() => Some(path),
        _ => None,
    };
    match &canonical {
        Some(path) => line(true, "root", path.display().to_string()),
        None => line(
            false,
            "root",
            format!("{} is not a readable directory", root.display()),
        ),
    }

    // A root that exists but cannot be listed would fail every request.
    let readable = canonical
        .as_ref()
        .and_then(|path| std::fs::read_dir(path).ok())
        .map(|mut entries| entries.next().is_some() || true);
    match readable {
        Some(true) => line(true, "root readable", "the directory lists".to_string()),
        _ => line(false, "root readable", "permission denied".to_string()),
    }

    match std::net::TcpListener::bind(addr) {
        Ok(listener) => {
            let bound = listener
                .local_addr()
                .map(|a| a.to_string())
                .unwrap_or_else(|_| addr.to_string());
            line(true, "bind", bound);
            drop(listener);
        }
        Err(e) => line(false, "bind", format!("{addr}: {e}")),
    }

    // Loopback is the supported shape; anything else is a deliberate choice that
    // deserves a warning rather than a failure.
    if let Ok(parsed) = addr.parse::<std::net::SocketAddr>() {
        if !parsed.ip().is_loopback() {
            println!(
                "  !     {:<22} {parsed} is not loopback: this build has no authentication",
                "public bind"
            );
        }
    }

    if failures == 0 {
        println!("== configuration ok ==");
        0
    } else {
        println!("== {failures} check(s) failed ==");
        1
    }
}

/// One line to stdout, where a closed pipe is not an error.
///
/// `csvx serve` is meant to run for hours, often under something that watches its first line. EPIPE must not become a panic.
fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{line}");
}

pub struct ServerConfig {
    pub addr: String,
    /// Every request path must resolve inside this directory.
    pub root: PathBuf,
    /// Open the viewer in a browser once the socket is listening. Failure is reported, never fatal.
    pub open: bool,
    /// A built frontend to serve at `/` instead of the built-in viewer. `None` keeps the self-contained page, so the binary still
    /// works when nobody ran `npm run build`.
    pub web: Option<PathBuf>,
    /// `csvx app` prints one sentence instead of URLs: the reader never asked for a port.
    pub quiet: bool,
}

pub fn run(cfg: ServerConfig) -> io::Result<()> {
    let root = cfg.root.canonicalize()?;
    // A previous run may have left materialised copies behind (the process was
    // killed before their Drop ran). Sweep anything older than an hour: bounded
    // junk is acceptable, silent accumulation is not.
    sweep_stale_temp();
    // 撞端口时给一句人话：命令行的用户不该读到 `os error 48`（双击启动那边早就处理成「已有一个在跑」了）。
    let listener = match TcpListener::bind(&cfg.addr) {
        Ok(listener) => listener,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!(
                    "{} 已经有一个 csvx 在跑：http://{}/（要另起一个就换 --port 或 --addr）",
                    cfg.addr, cfg.addr
                ),
            ))
        }
        Err(e) => return Err(e),
    };
    let local = listener.local_addr()?;
    if !local.ip().is_loopback() {
        eprintln!("warning: listening on {local}, not loopback — anyone who can reach this port can read files under {}", root.display());
    }
    // A reader that takes the first line and closes the pipe (a supervisor, a test harness, `head -1`) must not kill the
    // server: writing to a closed stdout raises EPIPE, and `println!` treats that as fatal. Logging may never be fatal.
    if !cfg.quiet {
        say(&format!(
            "csvx API on http://{local}  (root: {})",
            root.display()
        ));
    }
    // Which viewer this process is serving. Said out loud, because the two look nothing alike and a user should not have to
    // guess which one they are looking at — or whether their `npm run build` was picked up.
    match &cfg.web {
        Some(web) => {
            if web.join("index.html").is_file() {
                WEB_ROOT.set(web.clone()).ok();
                if !cfg.quiet {
                    say(&format!(
                        "  app   {:<22} {} (the built frontend)",
                        "viewer",
                        web.display()
                    ));
                }
            } else {
                if !cfg.quiet {
                    say(&format!(
                        "  !     {:<22} {} has no index.html — serving the built-in viewer",
                        "viewer",
                        web.display()
                    ));
                }
            }
        }
        None => {
            if !cfg.quiet {
                say(&format!(
                    "  app   {:<22} the built-in viewer (no frontend next to this binary; pass --web <dir> for the full app)",
                    "viewer"
                ));
            }
        }
    }
    if cfg.open {
        // The address is the one the listener actually bound, so the browser opens the page the server is serving.
        super::browser::open(&format!("http://{local}/"));
    }
    install_signal_handlers();
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    // The handler writes the global; this thread owns the copy the loop reads.
    std::thread::spawn({
        let flag = flag.clone();
        move || loop {
            if SHUTDOWN.swap(false, std::sync::atomic::Ordering::SeqCst) {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    serve_on_with(listener, root, flag)
}

/// Set once a SIGINT/SIGTERM arrives; the accept loop watches it.
///
/// Written from a signal handler, so it is a plain atomic store and nothing else.
static SHUTDOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Ask the accept loop to end. Used by app-page presence when the last page closes.
pub(crate) fn request_shutdown() {
    SHUTDOWN.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[cfg(unix)]
extern "C" fn on_signal(_signal: libc::c_int) {
    SHUTDOWN.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Install the handlers. Called once by `run`, not by tests, so a test process is not
/// accidentally shut down by another test's signal.
///
/// Unix only: Windows has no SIGTERM to catch, and the default Ctrl+C handling is what a
/// user of a console binary expects there. The graceful path still exists — it is just
/// triggered by process termination rather than by a signal we install.
#[cfg(unix)]
fn install_signal_handlers() {
    unsafe {
        // `signal` wants a numeric handler; going through a pointer keeps the function's
        // ABI instead of an integer cast of the item itself.
        let handler: libc::sighandler_t = {
            let pointer: *const () = on_signal as *const ();
            pointer as libc::sighandler_t
        };
        libc::signal(libc::SIGINT, handler);
        libc::signal(libc::SIGTERM, handler);
        // 关掉终端窗口发的是 SIGHUP。不处理它，双击启动就**没有出口**：窗口关了，服务还在跑、端口还占着，
        // 下次双击得到的是「Address already in use」（12-14 干净 HOME 实测：SIGHUP 后进程仍在监听 8787）。
        libc::signal(libc::SIGHUP, handler);
    }
}

#[cfg(not(unix))]
fn install_signal_handlers() {
    // Nothing to install: Ctrl+C terminates the process directly on Windows.
}

/// Remove materialised sheet copies left by an earlier, killed server.
fn sweep_stale_temp() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("csvs_sheet_") || !name.ends_with(".csv") {
            continue;
        }
        let too_old = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age.as_secs() > 3600);
        if too_old {
            std::fs::remove_file(entry.path()).ok();
        }
    }
}

/// Serve until the listener fails. Exposed for tests, which bind port 0.
/// Serve until the flag is set, then stop accepting and let running work finish.
///
/// "Graceful" means three concrete things: no new connections, running jobs get a
/// bounded chance to complete, and in-flight requests are not cut off mid-response.
pub fn serve_on_with(
    listener: TcpListener,
    root: PathBuf,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
) -> io::Result<()> {
    let root = Arc::new(root);
    let jobs = JobRegistry::new();
    let cache = ResultCache::default();
    listener.set_nonblocking(true)?;
    let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    while !shutdown.load(std::sync::atomic::Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _peer)) => {
                // Accepted in nonblocking mode; the handler wants a blocking socket.
                stream.set_nonblocking(false)?;
                let root = Arc::clone(&root);
                let jobs = jobs.clone();
                let cache = cache.clone();
                let active = Arc::clone(&active);
                active.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::spawn(move || {
                    let _ = handle(stream, &root, &jobs, &cache);
                    active.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                });
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(_) => continue,
        }
    }
    // No new connections from here on. Give running jobs a bounded chance, then let the
    // process exit; nothing is killed silently, the client polling /job sees the state.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        let running = jobs
            .list()
            .iter()
            .filter(|job| matches!(job.state, csvx_core::jobs::JobState::Running))
            .count();
        let in_flight = active.load(std::sync::atomic::Ordering::SeqCst);
        if running == 0 && in_flight == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Ok(())
}

/// How long a client may take to send a request, and how long it may take to read one.
///
/// Without these, a half-open connection holds a thread until the OS gives up — and a
/// browser tab that was closed mid-page is exactly that client.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const WRITE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// A request line longer than this is not a real request: it is a body sent to a GET.
///
/// It sits above the query limit on purpose: the line carries the method and path too,
/// so a request whose *query* is over the limit should be told that (`414`), not have all
/// its parameters blamed.
const MAX_REQUEST_LINE: usize = 24 * 1024;
/// Headers beyond this are refused instead of buffered.
const MAX_HEADER_LINES: usize = 64;

fn handle(
    mut stream: TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    cache: &ResultCache,
) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    if request_line.len() > MAX_REQUEST_LINE {
        return respond_json(
            &mut stream,
            400,
            &format!(
                r#"{{"error":{},"parameter":"url","hint":{}}}"#,
                json_str("the request line is too long"),
                json_str("this API takes its parameters in the URL, so shorten it")
            ),
        );
    }
    // This API has no bodies and no auth, but two headers matter: the validator a
    // client already holds, and whether it only wants the headers of a GET (HEAD).
    let mut if_none_match: Option<String> = None;
    let mut accept_gzip = false;
    // `Range: bytes=start-end`, single range only. Multi-range is a CDN feature; a
    // resumable download needs exactly this one.
    let mut range: Option<(u64, Option<u64>)> = None;
    let mut header_lines = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        header_lines += 1;
        if header_lines > MAX_HEADER_LINES || line.len() > MAX_REQUEST_LINE {
            return respond_json(
                &mut stream,
                400,
                &format!(
                    r#"{{"error":"too many or too-long headers","parameter":"headers","hint":{}}}"#,
                    json_str("this API takes its parameters in the URL, so send few headers")
                ),
            );
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("accept-encoding:") && lower.contains("gzip") {
            accept_gzip = true;
        }
        if let Some(rest) = lower.strip_prefix("range:") {
            let raw = line[lower.len() - rest.len()..].trim();
            if let Some(spec) = raw.strip_prefix("bytes=") {
                let mut parts = spec.splitn(2, '-');
                let start = parts.next().and_then(|v| v.trim().parse::<u64>().ok());
                let end = parts
                    .next()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .and_then(|v| v.parse::<u64>().ok());
                if let Some(start) = start {
                    range = Some((start, end));
                }
            }
        }
        if let Some(rest) = lower.strip_prefix("if-none-match:") {
            if_none_match = Some(
                line[lower.len() - rest.len()..]
                    .trim()
                    .trim_start_matches("W/")
                    .to_string(),
            );
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    http_ctx::set(http_ctx::Request {
        head_only: method == "HEAD",
        if_none_match,
        range,
        route: format!("{method} {}", target.split('?').next().unwrap_or(target)),
        started: std::time::Instant::now(),
        accept_gzip,
        local: stream.local_addr().ok(),
    });
    let (path, query_string) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };

    if method == "OPTIONS" {
        // Preflight: 204 with the allow list; the browser then sends the real request.
        return respond(&mut stream, 204, "");
    }
    const MAX_QUERY: usize = 16 * 1024;
    if query_string.len() > MAX_QUERY {
        return respond_json(
            &mut stream,
            414,
            &format!(
                r#"{{"error":{}}}"#,
                json_str("the query string is longer than 16 KB; narrow the request")
            ),
        );
    }
    let params = parse_query(query_string);
    // A parameter nobody reads must not be silently ignored: the caller would think it was
    // honoured. /spec is the list of what each route takes, but it is not yet complete —
    // several keys are read through helpers that take the name as a variable — so the strict
    // check is opt-in until that is fixed, rather than a default that would reject real work.
    if strict_params() {
        if let Some(bad) = unknown_parameter(path, &params) {
            return respond_json(
                &mut stream,
                400,
                &format!(
                    r#"{{"error":{},"parameter":{},"route":{},"hint":{}}}"#,
                    json_str(&format!("unknown parameter {bad}")),
                    json_str(&bad),
                    json_str(path),
                    json_str("GET /spec lists the parameters each route takes")
                ),
            );
        }
    }

    // Writes are POST; everything else is a read.
    if method == "POST" {
        return match path {
            "/split" => start_split(&mut stream, root, jobs, &params),
            "/merge" => start_merge(&mut stream, root, jobs, &params),
            "/verify" => start_verify(&mut stream, root, jobs, &params),
            "/warm" => start_warm(&mut stream, root, jobs, cache, &params),
            "/index" => start_index(&mut stream, root, jobs, &params),
            "/parquet" => start_parquet(&mut stream, root, jobs, &params),
            "/job" => job_cancel(&mut stream, jobs, &params),
            "/sort" => start_sort(&mut stream, root, jobs, &params),
            "/dedupe" => start_dedupe(&mut stream, root, jobs, &params),
            "/partition" => start_partition(&mut stream, root, jobs, &params),
            "/lookup" => start_lookup(&mut stream, root, jobs, &params),
            "/concat" => start_concat(&mut stream, root, jobs, &params),
            "/columns" => start_columns_reshape(&mut stream, root, jobs, &params),
            "/journal-discard" => journal_discard(&mut stream, root, &params),
            "/convert" => start_convert(&mut stream, root, jobs, &params),
            "/copy" => start_copy(&mut stream, root, jobs, &params),
            "/edit" => edit_apply(&mut stream, root, jobs, &params),
            "/xlsx" => xlsx_mutate(&mut stream, root, &params),
            "/appswitch" => app_switch(&mut stream),
            "/apppage" => app_page(&mut stream, &params),
            "/replace" => replace_endpoint(&mut stream, root, &params),
            _ => respond_json(
                &mut stream,
                404,
                &format!(
                    r#"{{"error":"unknown endpoint","parameter":"path","hint":{}}}"#,
                    json_str("GET /spec lists every route")
                ),
            ),
        };
    }
    if method != "GET" && method != "HEAD" {
        return respond_json(
            &mut stream,
            405,
            &format!(
                r#"{{"error":"method not allowed","parameter":"method","hint":{}}}"#,
                json_str("GET /spec lists which routes read and which write")
            ),
        );
    }

    match path {
        "/" | "/index.html" => match web_file("index.html") {
            // The built frontend when one was pointed at, the self-contained page otherwise. Same route, so the address a
            // first-run user is told to open is always right.
            Some(bytes) => respond_bytes(
                &mut stream,
                200,
                "text/html; charset=utf-8",
                "inline",
                &inject_api_hint(&bytes),
            ),
            None => respond_html(&mut stream, 200, VIEWER_HTML),
        },
        _ if path.starts_with("/assets/") => match web_file(&path[1..]) {
            Some(bytes) => respond_bytes(&mut stream, 200, asset_type(path), "inline", &bytes),
            None => respond_json(
                &mut stream,
                404,
                r#"{"error":"no such asset","parameter":"path","hint":"the built frontend is not being served; run csvx serve without --web"}"#,
            ),
        },
        "/health" => health_endpoint(&mut stream, root),
        "/appstatus" => app_status(&mut stream, root),
        "/demo" => demo_endpoint(&mut stream, root),
        "/metrics" => metrics_endpoint(&mut stream, jobs),
        "/meta" => meta(&mut stream, root, &params),
        "/rows" => rows(&mut stream, root, &params, cache),
        "/stats" => stats(&mut stream, root, &params),
        "/formula" => formula_endpoint(&mut stream, root, &params),
        "/filter" => filter(&mut stream, root, &params),
        "/search" => search(&mut stream, root, &params),
        "/validate" => validate_endpoint(&mut stream, root, &params),
        "/files" => files(&mut stream, root, &params),
        "/footprint" => footprint_endpoint(&mut stream, root, &params),
        "/analyze" => analyze(&mut stream, root, &params),
        "/edit" => edit_state(&mut stream, root, &params),
        "/sheet" => sheet_meta(&mut stream, root, &params),
        "/xlsx" => xlsx_endpoint(&mut stream, root, &params),
        "/columns" => columns_endpoint(&mut stream, root, &params),
        "/capabilities" => capabilities_endpoint(&mut stream),
        "/spec" => spec_endpoint(&mut stream),
        "/ops" => respond_json(&mut stream, 200, &csvx_core::contract::operations_json()),
        "/report" => report_endpoint(&mut stream, root, &params),
        "/gate" => gate_endpoint(&mut stream, root, &params),
        "/schema" => {
            if params.contains_key("diff") {
                schema_diff_endpoint(&mut stream, root, &params)
            } else {
                columns_endpoint(&mut stream, root, &params)
            }
        }
        "/cell" => cell_endpoint(&mut stream, root, &params),
        "/journal" => journal_endpoint(&mut stream, root, &params),
        "/groupby" => group_by(&mut stream, root, cache, &params),
        "/pivot" => pivot_endpoint(&mut stream, root, cache, &params),
        "/style" => style_endpoint(&mut stream, root, &params),
        "/chart" => chart_endpoint(&mut stream, root, &params),
        "/layout" => layout_endpoint(&mut stream, root, &params),
        "/book" => book_endpoint(&mut stream, root, &params),
        "/download" => download(&mut stream, root, &params),
        "/export" => export(&mut stream, root, &params),
        "/query" => query(&mut stream, root, &params),
        "/job" => {
            if params.get("action").map(String::as_str) == Some("cancel") {
                job_cancel(&mut stream, jobs, &params)
            } else {
                job_status(&mut stream, jobs, &params)
            }
        }
        "/jobs" => job_list(&mut stream, jobs),
        _ => {
            // Same list the capabilities call publishes, built the same way.
            let endpoints: Vec<String> = READ_ROUTES.iter().map(|r| json_str(r)).collect();
            let writes: Vec<String> = WRITE_ROUTES.iter().map(|w| json_str(w)).collect();
            respond_json(
                &mut stream,
                404,
                &format!(
                    r#"{{"error":"unknown endpoint","endpoints":[{}],"writes":[{}]}}"#,
                    endpoints.join(","),
                    writes.join(",")
                ),
            )
        }
    }
}

/// The parameters each route reads, and the fields it answers with.
///
/// This is the machine-readable half of the contract: `/spec` publishes it and tests
/// compare it against the live responses, so a field that moves or a parameter that is
/// renamed fails a test instead of a client.
/// Parameters a route declares but its *read* side refuses: the spec lists one set per
/// route, so these belong to the write side only. The handlers below use this same table,
/// which is why it can be published without a second copy drifting from the code.
const WRITE_ONLY_PARAMS: &[(&str, &[&str])] = &[
    // `preview=1` is accepted on the transaction action: it returns the diff without
    // writing. The spec has to say so, or every client-side check reads it as an error.
    (
        "/edit",
        &["action", "row", "col", "value", "expect", "ops", "preview"],
    ),
    ("/columns", &["keep", "drop", "rename", "out"]),
];

fn write_only_param(route: &str) -> &'static [&'static str] {
    WRITE_ONLY_PARAMS
        .iter()
        .find(|(r, _)| *r == route)
        .map(|(_, names)| *names)
        .unwrap_or(&[])
}

const SPEC_PARAMS: &[(&str, &[&str])] = &[
    ("/warm", &["path", "delim", "sql"]),
    ("/stats", &["path", "sample", "apply-edits", "delim"]),
    ("/formula", &["path", "expr", "row", "delim"]),
    ("/jobs", &["path", "delim"]),
    ("/job", &["id", "action"]),
    ("/index", &["path", "interval", "delim"]),
    (
        "/export",
        &[
            "path",
            "where",
            "whereAny",
            "columns",
            "format",
            "order",
            "desc",
            "limit",
            "start",
            "sql",
            "apply-edits",
            "delim",
            "encoding",
            "archive",
            "parts",
        ],
    ),
    (
        "/edit",
        &[
            "path", "action", "row", "col", "value", "cells", "ops", "preview", "formula",
            "expect", "stamp", "after", "name", "into", "from", "to", "where", "by", "delim",
            "count", "cols", "key", "out", "columns", "format", "from-row", "to-row",
        ],
    ),
    ("/download", &["path", "delim"]),
    (
        "/report",
        &["path", "spec", "specText", "format", "title", "lang"],
    ),
    (
        "/gate",
        &["path", "minRows", "maxEmpty", "unique", "uniqueGlobal"],
    ),
    ("/analyze", &["path", "distinctCap", "apply-edits", "delim"]),
    ("/", &[]),
    ("/validate", &["path", "checks", "delim", "limit"]),
    (
        "/schema",
        &["path", "diff", "sample", "delim", "kind", "limit", "name"],
    ),
    (
        "/lookup",
        &[
            "path",
            "key",
            "from",
            "get",
            "out",
            "refKey",
            "maxKeys",
            "apply-edits",
            "delim",
            "engine",
        ],
    ),
    (
        "/rows",
        &[
            "path",
            "start",
            "count",
            "where",
            "whereAny",
            "order",
            "desc",
            "columns",
            "start-col",
            "count-cols",
            "keys",
            "sql",
            "format",
            "delim",
            "rowIds",
        ],
    ),
    (
        "/columns",
        &[
            "path", "name", "kind", "limit", "sample", "delim", "keep", "drop", "rename", "out",
        ],
    ),
    (
        "/concat",
        &[
            "paths",
            "dir",
            "out",
            "ignoreHeader",
            "byName",
            "delim",
            "engine",
        ],
    ),
    ("/convert", &["path", "out", "from", "to", "mkdir"]),
    ("/copy", &["path", "out", "apply-edits", "delim"]),
    ("/meta", &["path", "delim"]),
    ("/cell", &["path", "row", "col", "delim"]),
    ("/journal", &["path", "delim"]),
    ("/journal-discard", &["path"]),
    (
        "/xlsx",
        &["path", "sheet", "limit", "delim", "action", "value"],
    ),
    (
        "/replace",
        &[
            "path", "find", "value", "columns", "case", "exact", "preview", "max", "delim",
        ],
    ),
    ("/sheet", &["path", "delim"]),
    ("/health", &[]),
    ("/demo", &[]),
    ("/capabilities", &[]),
    ("/spec", &[]),
    ("/ops", &[]),
    ("/metrics", &[]),
    ("/parquet", &["path", "delim"]),
    (
        "/search",
        &[
            "path",
            "q",
            "columns",
            "regex",
            "case",
            "exact",
            "limit",
            "apply-edits",
            "delim",
            "cursor",
        ],
    ),
    (
        "/filter",
        &[
            "path",
            "where",
            "columns",
            "order",
            "desc",
            "limit",
            "apply-edits",
            "delim",
            "cursor",
        ],
    ),
    (
        "/groupby",
        &[
            "path",
            "by",
            "agg",
            "order",
            "desc",
            "maxGroups",
            "apply-edits",
            "delim",
            "engine",
        ],
    ),
    (
        "/pivot",
        &[
            "path",
            "rows",
            "cols",
            "values",
            "delim",
            "engine",
            "qualify",
            "maxColumns",
            "maxCells",
            "apply-edits",
        ],
    ),
    (
        "/chart",
        &[
            "path",
            "x",
            "y",
            "type",
            "series",
            "delim",
            "engine",
            "maxPoints",
            "sortByValue",
            "desc",
            "apply-edits",
        ],
    ),
    ("/style", &["path", "rules", "start", "count"]),
    ("/layout", &["path", "key", "column", "value"]),
    ("/appstatus", &[]),
    ("/appswitch", &[]),
    ("/apppage", &["action", "id"]),
    ("/files", &["dir", "ext", "limit", "root"]),
    ("/footprint", &["dir"]),
    ("/book", &["max", "root"]),
    ("/query", &["path", "sql", "limit", "delim"]),
    (
        "/sort",
        &["path", "by", "desc", "out", "bufMb", "apply-edits", "delim"],
    ),
    (
        "/dedupe",
        &["path", "by", "out", "maxKeys", "apply-edits", "delim"],
    ),
    (
        "/partition",
        &[
            "path",
            "by",
            "format",
            "out",
            "maxPartitions",
            "apply-edits",
            "delim",
        ],
    ),
    (
        "/split",
        &[
            "path",
            "format",
            "out",
            "delim",
            "splits",
            "size",
            "bufMb",
            "threads",
            "columns",
            "level",
            "overwrite",
        ],
    ),
    ("/merge", &["path", "out", "chunks", "delim", "overwrite"]),
    ("/verify", &["path", "splits", "delim"]),
    (
        "/edit",
        &[
            "path", "action", "row", "col", "value", "expect", "name", "out", "where", "delim",
            "after", "by", "count", "formula", "from", "from-row", "into", "key", "to", "to-row",
            "cols",
        ],
    ),
];

/// Response fields, per route. Empty means "not JSON" (files, jobs with their own shape).
const SPEC_FIELDS: &[(&str, &[&str])] = &[
    ("/report", &[]),
    (
        "/gate",
        &[
            "passed",
            "rows",
            "empty",
            "uniqueValues",
            "uniqueDuplicates",
            "failures",
        ],
    ),
    (
        "/rows",
        &[
            "start",
            "count",
            "requested",
            "limit",
            "total",
            "totalExact",
            "hasMore",
            "pastEnd",
            "columns",
            "frozenColumns",
            "rows",
            "rowKeys",
            "edited",
            "operations",
        ],
    ),
    (
        "/columns",
        &["count", "totalColumns", "shown", "kindFilter", "columns"],
    ),
    ("/cell", &["row", "column", "value", "key", "total"]),
    (
        "/journal",
        &[
            "stamp",
            "operations",
            "count",
            "redo",
            "redoCount",
            "canUndo",
            "canRedo",
            "damaged",
        ],
    ),
    (
        "/sheet",
        &[
            "stamp",
            "columns",
            "rows",
            "edited",
            "operations",
            "parquet",
            "capabilities",
        ],
    ),
    ("/health", &["ok", "ready", "version", "root"]),
    (
        "/metrics",
        &[
            "uptimeSeconds",
            "requests",
            "errors4xx",
            "errors5xx",
            "slowRequests",
            "p50Ms",
            "p95Ms",
            "status",
            "routes",
            "latencyBuckets",
            "jobs",
        ],
    ),
    (
        "/capabilities",
        &[
            "version",
            "reads",
            "pathRequired",
            "writes",
            "editActions",
            "limits",
            "caches",
        ],
    ),
    ("/spec", &[]),
    ("/ops", &["version", "operations", "errorCodes"]),
];

/// Every GET route this server answers, in one place.
///
/// The dispatcher, the capabilities response and the 404 fallback all read this list,
/// because three copies of the same route list is how a new endpoint ends up served but
/// unadvertised (insert-column had exactly that problem in 2.8.0).
const READ_ROUTES: &[&str] = &[
    "/",
    "/health",
    "/appstatus",
    // Writes a file, but the docs treat it with the read routes: it is what the empty first screen calls, and it never
    // touches an existing sheet (idempotent), so it belongs with the harmless ones.
    "/demo",
    "/meta",
    "/rows",
    "/columns",
    "/schema",
    "/cell",
    "/journal",
    "/sheet",
    "/xlsx",
    "/capabilities",
    "/spec",
    "/ops",
    "/metrics",
    "/report",
    "/book",
    "/pivot",
    "/style",
    "/chart",
    "/layout",
    "/stats",
    "/formula",
    "/analyze",
    // 只读列目录：给「这个目录里有什么」用，不删不写。
    "/footprint",
    "/groupby",
    "/filter",
    "/search",
    "/validate",
    "/files",
    "/footprint",
    "/download",
    "/export",
    "/query",
    "/report",
    "/gate",
    "/job",
    "/jobs",
];

/// Reads that need `?path=`; the rest answer without a sheet.
const PATH_REQUIRED: &[&str] = &[
    "/meta",
    "/rows",
    "/columns",
    "/schema",
    "/cell",
    "/journal",
    "/sheet",
    "/xlsx",
    "/pivot",
    "/style",
    "/chart",
    "/layout",
    "/stats",
    "/formula",
    "/analyze",
    "/groupby",
    "/filter",
    "/search",
    "/validate",
    "/download",
    "/export",
    "/query",
    "/report",
    "/gate",
];

/// Every POST route, same rule.
/// Routes that accept `apply-edits=1`. Published by /capabilities so a front-end can decide
/// per route whether "show me the edited table" is available, instead of guessing.
const APPLY_EDIT_ROUTES: &[&str] = &[
    "/groupby", "/pivot", "/chart", "/export", "/filter", "/search", "/analyze", "/stats",
    "/lookup", "/sort", "/copy",
];

const WRITE_ROUTES: &[&str] = &[
    "POST /split",
    "POST /merge",
    "POST /verify",
    "POST /sort",
    "POST /dedupe",
    "POST /partition",
    "POST /lookup",
    "POST /concat",
    "POST /columns",
    "POST /convert",
    "POST /copy",
    "POST /warm",
    "POST /edit",
    // 显式丢弃 journal：只在「这条记录看起来不属于这张表」时才有人点它（12-16 的孤儿/陈旧提示）。
    "POST /journal-discard",
    "POST /xlsx",
    "POST /replace",
    "POST /index",
    "POST /parquet",
    "POST /appswitch",
    "POST /apppage",
];

/// A cheap fingerprint of the journal: ops + bytes + mtime.
///
/// Reads are lock-free, so a request can see state that changes a millisecond later.
/// This lets a client answer "is the screen I rendered still current?" without a
/// transaction: fetch it with `/sheet`, compare after a write, re-read if it moved.
/// It is a change detector, not a version clock — two edits that happen to restore the
/// same byte count and mtime second would look identical, and that is acceptable for
/// "should I refresh?" but not for correctness decisions. Those use `expect=`.
fn journal_stamp(path: &Path) -> String {
    let sidecar = Journal::sidecar(path);
    let meta = std::fs::metadata(&sidecar).ok();
    let ops = Journal::load(&sidecar).map(|j| j.len()).unwrap_or(0);
    format!(
        "{ops}:{}:{}",
        meta.as_ref().map(|m| m.len()).unwrap_or(0),
        meta.and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0)
    )
}

/// The query timeout, in milliseconds. Tunable for an operator whose box is slower (or
/// for a test that needs to see the timeout path without waiting thirty seconds).
fn query_timeout_ms() -> u64 {
    std::env::var("CSVX_QUERY_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|ms| *ms > 0)
        .unwrap_or(csvx_core::sql::DEFAULT_TIMEOUT_MS)
}

/// `POST /convert?path=&out=&from=&to=utf-8` — rewrite a file in another encoding.
///
/// A job: it streams the whole file. Useful to a browser that has a GBK export in the
/// served directory and needs UTF-8 text it can parse — the same capability
/// `csvx convert` has, and the same core `encoding::transcode`.
fn start_convert(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    // 批量转码要写进一个**还不存在的新目录**：`resolve_out` 只认已存在的父目录，所以这里显式允许建目录，
    // 而且建出来的每一层都必须仍在 root 之内（`starts_with(root)` 检查不放宽）。
    if params
        .get("mkdir")
        .is_some_and(|value| value == "1" || value == "true")
    {
        if let Some(rel) = params
            .get("out")
            .map(|value| value.trim_start_matches(['/', '\\']))
        {
            if let Some(parent) = root.join(rel).parent() {
                if parent.starts_with(root) && !parent.exists() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
        }
    }
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let from = match params.get("from").map(String::as_str).unwrap_or("auto") {
        "auto" | "" => None,
        name => match csvx_core::encoding::parse_name(name) {
            Some(encoding) => Some(encoding),
            None => {
                return bad_request(
                    stream,
                    &format!("unknown encoding {name:?}"),
                    "from",
                    "from=auto|utf-8|gbk|utf-16le",
                )
            }
        },
    };
    let to = match params.get("to").map(|t| t.to_ascii_lowercase()) {
        Some(ref name) if name == "utf-8" || name == "utf8" => {
            csvx_core::encoding::TextEncoding::Utf8 { bom: false }
        }
        Some(ref name) if name == "utf-8-bom" || name == "utf8-bom" || name == "bom" => {
            csvx_core::encoding::TextEncoding::Utf8 { bom: true }
        }
        None => csvx_core::encoding::TextEncoding::Utf8 { bom: false },
        Some(other) => {
            return bad_request(
                stream,
                &format!("--to only supports utf-8 or utf-8-bom (got {other})"),
                "to",
                "to=utf-8 or to=utf-8-bom",
            )
        }
    };
    let result_path = out.clone();
    let journal_path = csvx_core::workbook::Journal::sidecar(&input);
    let has_edits = journal_path.exists();
    let id = jobs.submit("convert", move |tx| {
        // 转换默认搬的是**磁盘上的原文件**，而编辑住在 `.journal` 里（实测：删掉 journal 编辑就没了）。
        // 于是「转换出来的 UTF-8 副本」曾经是没编辑过的表——批量转换面板只能警告，用户没有好路径。
        // 现在：有编辑就先物化，再转码这份物化结果；产物因此**含编辑**，原文件仍不动。
        let materialised = if has_edits {
            match csvx_core::sheet::materialize(
                &input,
                &csvx_core::sheet::ReadOptions::default(),
                &tx,
            ) {
                Ok(m) => Some(m),
                Err(e) => {
                    tx.send(ProgressEvent::Error(e.to_string())).ok();
                    return;
                }
            }
        } else {
            None
        };
        let source = materialised
            .as_ref()
            .map(|m| m.path())
            .unwrap_or(input.as_path());
        match csvx_core::encoding::transcode(source, &out, from, to, 8 * 1024 * 1024) {
            Ok(_) => {
                tx.send(ProgressEvent::Finished {
                    output: result_path,
                })
                .ok();
            }
            Err(e) => {
                // 先判「读不出来」再判「写不进去」：两张不同的路，修法也不同。原来一律按写入失败报，
                // 源文件权限 000 时用户会被告知「目录不允许写入」（12-15 实测）。
                let message = match std::fs::File::open(&input) {
                    Err(open_error) => csvx_core::errors::read_failure(&input, &open_error),
                    Ok(_) => write_failure(&out, &e),
                };
                tx.send(ProgressEvent::Error(message)).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// `POST /copy?path=&out=` — duplicate a sheet, optionally flattening the edits into it.
///
/// This is the "save as" the front-end needs: `/export` runs a query, `/copy` is a whole-file
/// duplicate, and with `apply-edits=1` the output is the edited table rather than the base file.
fn start_copy(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    // The grid shows the edited sheet, so a copy that wrote the base bytes would hand
    // the user a file that contradicts their screen. `apply-edits=1` stays accepted.
    let apply_edits = params
        .get("apply-edits")
        .is_some_and(|v| v == "1" || v == "true")
        || csvx_core::sheet::has_edits(&input);
    let delimiter = delimiter(params);
    let result_path = out.clone();
    let id = jobs.submit("copy", move |tx| {
        note_overwrite(&tx, &out);
        let materialised = if apply_edits {
            let read = csvx_core::sheet::ReadOptions { delimiter };
            match csvx_core::sheet::materialize(&input, &read, &tx) {
                Ok(m) => Some(m),
                Err(e) => {
                    tx.send(ProgressEvent::Error(e.to_string())).ok();
                    return;
                }
            }
        } else {
            None
        };
        let source: std::path::PathBuf = materialised
            .as_ref()
            .map(|m| m.path().to_path_buf())
            .unwrap_or_else(|| input.clone());
        match std::fs::copy(&source, &out) {
            Ok(_) => {
                tx.send(ProgressEvent::Finished {
                    output: result_path,
                })
                .ok();
            }
            Err(e) => {
                // Same rule as the edit-export job: name the file and the fix, not the errno.
                tx.send(ProgressEvent::Error(write_failure(&out, &e))).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// `POST /columns?path=&out=&keep=a,b` / `drop=` / `rename=old:new,old2:new2`.
///
/// The write twin of `GET /columns`: that one tells you what the columns are, this one
/// produces a file with a different set of them. A job, because it rewrites every row of
/// the file into a new file; the source is never touched.
fn start_columns_reshape(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let list = |name: &str| -> Vec<String> {
        params
            .get(name)
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let rename = match params.get("rename") {
        Some(text) => match csvx_core::reshape::ReshapeSpec::parse_renames(text) {
            Ok(pairs) => pairs,
            Err(e) => {
                return bad_request(stream, &e, "rename", "rename=old:new,old2:new2");
            }
        },
        None => Vec::new(),
    };
    let spec = csvx_core::reshape::ReshapeSpec {
        keep: list("keep"),
        drop: list("drop"),
        rename,
    };
    if spec.is_empty() {
        return bad_request(
            stream,
            "give at least one of keep, drop, rename",
            "keep",
            "keep=a,b or drop=c or rename=old:new",
        );
    }
    let delimiter = delimiter(params);
    let result_path = out.clone();
    let id = jobs.submit("columns", move |tx| {
        note_overwrite(&tx, &out);
        match csvx_core::reshape::reshape(&input, delimiter, &spec, &out, &tx) {
            Ok(_) => {
                tx.send(ProgressEvent::Finished {
                    output: result_path,
                })
                .ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(write_failure(&out, &e))).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// `POST /concat?paths=a.csv,b.csv&out=combined.csv` — stack files that share a header.
///
/// A job: it reads several files and writes one. Every input goes through the same path
/// guard as a read, and the output cannot escape the root either, so a client cannot use
/// this endpoint to concatenate `/etc/passwd` into something it can then download.
fn start_concat(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let list = params.get("paths").filter(|p| !p.trim().is_empty());
    let directory = params.get("dir").filter(|p| !p.trim().is_empty());
    if list.is_some() && directory.is_some() {
        return bad_request(
            stream,
            "use paths or dir, not both",
            "dir",
            "pass paths=a.csv,b.csv or dir=<subdirectory>",
        );
    }
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let mut inputs: Vec<PathBuf> = Vec::new();
    if let Some(directory) = directory {
        let relative = directory.trim_start_matches(['/', '\\']).to_string();
        let canonical = match root.join(&relative).canonicalize() {
            Ok(path) if path.is_dir() && path.starts_with(root) => path,
            _ => {
                return respond_json(
                    stream,
                    404,
                    &format!(
                        r#"{{"error":{}}}"#,
                        json_str(&format!(
                            "{directory} is not a directory inside the served directory"
                        ))
                    ),
                )
            }
        };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&canonical)
            .map_err(io::Error::other)?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
                    && path != &out
            })
            .collect();
        files.sort_by_key(|path| path.file_name().map(|name| name.to_os_string()));
        inputs = files;
    } else if let Some(list) = list {
        for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let relative = name.trim_start_matches(['/', '\\']).to_string();
            let candidate = match root.join(&relative).canonicalize() {
                Ok(path) if path.is_file() && path.starts_with(root) => path,
                _ => {
                    return respond_json(
                        stream,
                        404,
                        &format!(
                            r#"{{"error":{}}}"#,
                            json_str(&format!("{name} is not a file inside the served directory"))
                        ),
                    )
                }
            };
            inputs.push(candidate);
        }
    } else {
        return bad_request(
            stream,
            "paths or dir is required",
            "paths",
            "pass paths=a.csv,b.csv or dir=<subdirectory>",
        );
    }
    if inputs.len() < 2 {
        return bad_request(
            stream,
            "concat needs at least two files",
            if directory.is_some() { "dir" } else { "paths" },
            "pass paths=a.csv,b.csv or dir=<subdirectory with at least two .csv files>",
        );
    }
    let ignore_header = params
        .get("ignoreHeader")
        .is_some_and(|v| v == "1" || v == "true");
    let delimiter = delimiter(params);
    let engine = match engine::Engine::parse(params.get("engine").map(String::as_str).unwrap_or(""))
    {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };
    let planned = match engine::resolve_for_copy(engine, &inputs[0]) {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };
    let by_name = params
        .get("byName")
        .is_some_and(|v| v == "1" || v == "true");
    let result_path = out.clone();
    let id = jobs.submit("concat", move |tx| {
        note_overwrite(&tx, &out);
        metrics::shared().record_engine(planned.label());
        // `byName=1` aligns same-named columns first, so exports with a different column
        // order concatenate instead of failing on a header mismatch.
        let aligned;
        let effective: Vec<std::path::PathBuf> = if by_name {
            match csvx_core::concat::align_by_name(&inputs, delimiter) {
                Ok(guard) => {
                    aligned = guard;
                    aligned.paths().to_vec()
                }
                Err(e) => {
                    tx.send(ProgressEvent::Error(e.to_string())).ok();
                    return;
                }
            }
        } else {
            inputs.clone()
        };
        let result = match planned {
            engine::Engine::Sql => {
                engine::concat_sql(&effective, &out, delimiter, ignore_header, &tx).map(|_| ())
            }
            _ => csvx_core::concat::concat(&effective, &out, delimiter, ignore_header, &tx)
                .map(|_| ()),
        };
        match result {
            Ok(_) => {
                tx.send(ProgressEvent::Finished {
                    output: result_path,
                })
                .ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(write_failure(&out, &e))).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// `GET /schema?path=&diff=<other>` — the same document `schema --diff --json` prints.
///
/// Column lists come from the sampling path, not from the index: comparing two files' schemas
/// should not build an index over either of them. The comparison itself is
/// `core::schema::diff`, so the CLI and this endpoint cannot drift apart.
fn schema_diff_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(other) = params.get("diff").filter(|d| !d.trim().is_empty()) else {
        return bad_request(
            stream,
            "diff is required",
            "diff",
            "pass diff=<another file>",
        );
    };
    let other_path = match root.join(other.trim_start_matches(['/', '\\'])) {
        p if p.exists() => p,
        _ => {
            return respond_json(
                stream,
                404,
                &format!(
                    r#"{{"error":{}}}"#,
                    json_str(&format!("the file {other} is not there"))
                ),
            )
        }
    };
    let sample = params
        .get("sample")
        .and_then(|v| v.parse().ok())
        .unwrap_or(64u64);
    let mine = match csvx_core::sheet::schema_sample(&path, delimiter(params), sample) {
        Ok(columns) => columns,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let theirs = match csvx_core::sheet::schema_sample(&other_path, delimiter(params), sample) {
        Ok(columns) => columns,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let mine_names: Vec<String> = mine.iter().map(|c| c.name.clone()).collect();
    let theirs_names: Vec<String> = theirs.iter().map(|c| c.name.clone()).collect();
    let diff = csvx_core::schema::diff(&mine_names, &theirs_names);
    respond_json(stream, 200, &diff.to_json())
}

/// `GET /validate?path=&checks=qty>=0;city:not-empty` — the CLI's `validate`, on HTTP.
///
/// Read-only: it reports what is wrong and never deletes anything. The journal is applied
/// like every other read path, so a cell you fixed in the grid is validated at its new
/// value. The report is the core `Report`'s own JSON, so CLI `--json` and this endpoint
/// cannot drift apart.
fn validate_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(checks) = params.get("checks").filter(|c| !c.trim().is_empty()) else {
        return bad_request(
            stream,
            "checks is required",
            "checks",
            "pass checks=qty>=0;city:not-empty (semicolon separated)",
        );
    };
    let mut rules = Vec::new();
    for text in checks.split(';').map(str::trim).filter(|t| !t.is_empty()) {
        match csvx_core::validate::Rule::parse(text) {
            Ok(rule) => rules.push(rule),
            Err(e) => {
                return bad_request(
                    stream,
                    &format!("cannot parse the check {text:?}: {e}"),
                    "checks",
                    "a check is \"col:not-empty\", \"col:date\" or \"col>=value\"",
                )
            }
        }
    }
    let ops =
        match csvx_core::workbook::Journal::load(&csvx_core::workbook::Journal::sidecar(&path)) {
            Ok(journal) => journal.ops().to_vec(),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
    // `limit` bounds the scan: the full-file count on a 2.5 GB sheet is a tens-of-seconds
    // request, and a preview that validates its visible window does not need it.
    let limit: Option<u64> = match params.get("limit").filter(|v| !v.is_empty()) {
        Some(text) => match text.parse::<u64>() {
            Ok(0) | Err(_) => {
                return bad_request(
                    stream,
                    "limit must be a positive row count",
                    "limit",
                    "limit=1000 (or omit it for the whole file)",
                )
            }
            Ok(n) => Some(n),
        },
        None => None,
    };
    let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
    drop(rx);
    let budget = std::time::Duration::from_millis(query_timeout_ms());
    match csvx_core::validate::validate_with_budget(
        &path,
        &ops,
        &rules,
        delimiter(params),
        limit,
        Some(budget),
        &tx,
    ) {
        // 200 with `"ok":false` rather than 4xx: the request was fine, the data is not.
        Ok(report) => respond_json(stream, 200, &report.to_json()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut => respond_json(
            stream,
            504,
            &format!(
                r#"{{"error":{},"parameter":"limit","hint":{}}}"#,
                json_str(TIMEOUT_ERROR),
                json_str("pass limit= to check a window: the full scan stopped at its time budget")
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// `POST /lookup?path=&key=&from=&get=&out=` — copy columns from another file by key.
///
/// A job, because it reads both files and writes a result: the caller polls `/job`.
fn start_lookup(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let Some(key) = params.get("key").filter(|k| !k.is_empty()) else {
        return bad_request(
            stream,
            "key is required",
            "key",
            "pass key=<column in this file>",
        );
    };
    let Some(reference_name) = params.get("from").filter(|f| !f.is_empty()) else {
        return bad_request(
            stream,
            "from is required",
            "from",
            "pass from=<reference file>",
        );
    };
    // The reference goes through the same guard as a read: canonicalise, then require it
    // to stay inside the root. Checking `exists` alone let `../../etc/passwd` through on
    // a Linux box where that path resolves; the macOS temp layout hid it.
    let reference = match root
        .join(reference_name.trim_start_matches(['/', '\\']))
        .canonicalize()
    {
        Ok(path) if path.starts_with(root) && path.is_file() => path,
        _ => {
            return respond_json(
                stream,
                404,
                &format!(
                    r#"{{"error":{}}}"#,
                    json_str(&format!(
                    "the reference file {reference_name} is not a file inside the served directory"
                ))
                ),
            )
        }
    };
    let take: Vec<String> = params
        .get("get")
        .map(|g| {
            g.split(',')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if take.is_empty() {
        return bad_request(
            stream,
            "get is required",
            "get",
            "pass get=a,b (columns to copy)",
        );
    }
    let reference_key = params
        .get("refKey")
        .cloned()
        .unwrap_or_else(|| key.to_string());
    let max_keys: usize = params
        .get("maxKeys")
        .and_then(|v| v.parse().ok())
        .unwrap_or(5_000_000);
    let options = csvx_core::lookup::LookupOptions {
        key: key.to_string(),
        reference,
        reference_key,
        take,
        max_keys,
    };
    let delimiter = delimiter(params);
    // The CLI could pick an engine for lookup and HTTP could not; same capability, two
    // answers, which is exactly the drift the engine work is supposed to remove.
    let engine = match engine::Engine::parse(params.get("engine").map(String::as_str).unwrap_or(""))
    {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };
    let planned = match engine::resolve(engine, &input) {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };
    let result_path = out.clone();
    let apply_edits = params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    let id = jobs.submit("lookup", move |tx| {
        metrics::shared().record_engine(planned.label());
        // `apply-edits=1` looks up the edited main file; the reference stays a plain file.
        let materialised = if apply_edits {
            let read = csvx_core::sheet::ReadOptions { delimiter };
            match csvx_core::sheet::materialize(&input, &read, &tx) {
                Ok(m) => Some(m),
                Err(e) => {
                    tx.send(ProgressEvent::Error(e.to_string())).ok();
                    return;
                }
            }
        } else {
            None
        };
        let source: std::path::PathBuf = materialised
            .as_ref()
            .map(|m| m.path().to_path_buf())
            .unwrap_or_else(|| input.clone());
        // `/lookup` overwrites its output like the other writers, but it was the one that never said so: re-running the same join
        // replaced the previous result silently. Say it before writing, the way the other endpoints do.
        note_overwrite(&tx, &out);
        // The summary already knows how many rows found no partner. It used to be thrown away with `.map(|_| ())`,
        // which left the client unable to say "5 行没有匹配" — quieter than Excel's #N/A, and the one number a reader needs.
        let result = match planned {
            engine::Engine::Sql => engine::lookup_sql(&source, delimiter, &out, &options, &tx)
                .map(|summary| (summary.main_rows, summary.matched, summary.missing)),
            _ => csvx_core::lookup::lookup(&source, delimiter, &out, &options, &tx)
                .map(|summary| (summary.main_rows, summary.matched, summary.missing)),
        };
        match result {
            Ok((rows, matched, missing)) => {
                // Said before Finished so the client reads it from the message list rather than recomputing it.
                tx.send(ProgressEvent::Info(format!(
                    "matched {matched} of {rows}; missing {missing}"
                )))
                .ok();
                tx.send(ProgressEvent::Finished {
                    output: result_path,
                })
                .ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(e.to_string())).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// `GET /metrics` — request counts, latency percentiles and error distribution.
///
/// Counts come from one place (`respond`), so a new endpoint is measured without
/// remembering to measure it.
fn metrics_endpoint(stream: &mut TcpStream, jobs: &JobRegistry) -> io::Result<()> {
    let all = jobs.list();
    let running = all
        .iter()
        .filter(|job| matches!(job.state, csvx_core::jobs::JobState::Running))
        .count();
    let body = metrics::shared().to_json((all.len(), running));
    respond_json(stream, 200, &body)
}

/// `GET /health` — liveness and readiness in one answer.
///
/// Ready means "I can answer questions about files right now": the served directory
/// lists. Liveness alone would say `ok` for a process that can no longer read its root.
/// Write the sample sheet into the served directory, so a brand-new user has something to look at.
///
/// Without it the first screen says 「这个文件夹里没有 csv / tsv 文件」 and stops: the only way forward is to find a CSV on
/// disk first. This is the same generator `csvx demo` uses, so the sheet a first-run user sees is the one the docs quote.
fn demo_endpoint(stream: &mut TcpStream, root: &Path) -> io::Result<()> {
    let path = root.join("orders.csv");
    if path.exists() {
        // Already there: reopening is idempotent, and overwriting would discard whatever the user has done to it.
        return respond_json(
            stream,
            200,
            &format!(
                r#"{{"ok":true,"path":{},"created":false}}"#,
                json_str("orders.csv")
            ),
        );
    }
    match csvx_core::demo::write_sample(&path) {
        Ok((rows, _bytes)) => respond_json(
            stream,
            200,
            &format!(
                r#"{{"ok":true,"path":{},"created":true,"rows":{rows}}}"#,
                json_str("orders.csv")
            ),
        ),
        Err(error) => respond_json(
            stream,
            500,
            &format!(
                r#"{{"error":{},"hint":{}}}"#,
                json_str(&format!("cannot write the sample: {error}")),
                json_str("换一个有写入权限的目录，或手动把 CSV 放进来")
            ),
        ),
    }
}

/// Where the built frontend lives for this process, if one was pointed at.
static WEB_ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// A file from the built frontend, if it is being served and the path stays inside it.
///
/// The path comes from the request, so it is resolved against the web root and rejected if it escapes — the same rule the served
/// folder follows, applied to the one other place that reads files by name.
fn web_file(relative: &str) -> Option<Vec<u8>> {
    let root = WEB_ROOT.get()?;
    let cleaned = relative.trim_start_matches('/');
    if cleaned.contains("..") || cleaned.starts_with('/') {
        return None;
    }
    let path = root.join(cleaned);
    let canonical = path.canonicalize().ok()?;
    if !canonical.starts_with(root.canonicalize().ok()?) {
        return None;
    }
    std::fs::read(canonical).ok()
}

/// A Content-Type for the handful of file kinds a built frontend ships.
fn asset_type(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        Some("json") => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Tell the page which server is serving it.
///
/// The app's default is the documented port 8765, but `csvx serve` defaults to 8787 — so a first-time user could run the command the
/// docs give, watch the browser open, and land on 「连不上本地服务」 while the server was running right there. The page cannot guess
/// its own API address from `location` either: the same bundle is also served by static hosts during tests and by Vite in development.
/// So the server that ships the page says it, in one meta tag, and only pages served by `csvx serve` get the hint.
fn inject_api_hint(html: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(html);
    let Some(local) = http_ctx::current_local_addr() else {
        return html.to_vec();
    };
    let tag = format!(r#"<meta name="csvx-api" content="http://{local}">"#);
    let injected = match text.find("<head>") {
        Some(at) => {
            let after = at + "<head>".len();
            format!("{}{}{}", &text[..after], tag, &text[after..])
        }
        None => format!("{tag}{text}"),
    };
    injected.into_bytes()
}

fn health_endpoint(stream: &mut TcpStream, root: &Path) -> io::Result<()> {
    let ready = std::fs::read_dir(root).is_ok();
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"ok":true,"ready":{},"version":{},"root":{},"duckdb":{}}}"#,
            ready,
            json_str(env!("CARGO_PKG_VERSION")),
            json_str(&root.to_string_lossy()),
            engine::sql_available()
        ),
    )
}

/// `GET /spec` — what this backend accepts and answers, as data.
///
/// Pointing a client generator at a prose document is how field names drift; this is
/// generated from the same tables the server uses, and tests compare it with live
/// responses and with `docs/API.md`.
fn spec_endpoint(stream: &mut TcpStream) -> io::Result<()> {
    let routes: Vec<String> = READ_ROUTES.iter().map(|r| json_str(r)).collect();
    let writes: Vec<String> = WRITE_ROUTES.iter().map(|w| json_str(w)).collect();
    let needed: Vec<String> = PATH_REQUIRED.iter().map(|r| json_str(r)).collect();
    let params = |rows: &[(&str, &[&str])]| -> String {
        let items: Vec<String> = rows
            .iter()
            .map(|(route, names)| {
                format!(
                    "{}:[{}]",
                    json_str(route),
                    names
                        .iter()
                        .map(|n| json_str(n))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .collect();
        format!("{{{}}}", items.join(","))
    };
    let fields = params(SPEC_FIELDS);
    let body = format!(
        r#"{{"version":{},"cors":true,"etag":true,"reads":[{}],"writes":[{}],"pathRequired":[{}],"caches":["parquet"],"limits":{{"rowsPerRequest":{MAX_ROWS_PER_REQUEST},"queryRows":10000,"querySeconds":{}}},"params":{},"writeOnlyParams":{},"fields":{},"errors":{{{}}}}}"#,
        json_str(env!("CARGO_PKG_VERSION")),
        routes.join(","),
        writes.join(","),
        needed.join(","),
        query_timeout_ms() / 1000,
        params(SPEC_PARAMS),
        params(WRITE_ONLY_PARAMS),
        fields,
        status_notes_json()
    );
    respond_json(stream, 200, &body)
}

/// `GET /capabilities` — one call that tells a front-end what this backend can do.
///
/// A client should not have to read a document to learn which writes exist, how many
/// rows a window may ask for, or that a write can be made conditional. Everything here
/// is generated from the same constants the handlers use, so it cannot drift.
/// `GET /cell?path=t.csv&row=3&col=city` — one cell, by name.
///
/// The counterpart of `expect=`: read the value, decide, then write conditionally. A
/// front-end that wants only that one value should not pay for a whole window.
fn cell_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let (Some(row), Some(column)) = (
        params.get("row").and_then(|v| v.parse::<u64>().ok()),
        params.get("col"),
    ) else {
        return bad_request(
            stream,
            "cell needs row and col",
            "row",
            "row=<n>&col=<name>",
        );
    };
    if row == 0 {
        return bad_request(
            stream,
            "rows are 1-based; row 1 is the first data row",
            "row",
            "pass row=1 for the first row",
        );
    }
    let sheet = match csvx_core::sheet::Sheet::open(
        &path,
        csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        },
    ) {
        Ok(sheet) => sheet,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let columns = match sheet.columns() {
        Ok(columns) => columns,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let Some(slot) = columns.iter().position(|c| c == column) else {
        return bad_request(
            stream,
            "column not found",
            "col",
            &format!("available: {}", columns.join(", ")),
        );
    };
    let window = match sheet.window(row - 1, 1) {
        Ok(window) => window,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let Some(cells) = window.rows.first() else {
        return respond_json(
            stream,
            404,
            &format!(
                r#"{{"error":"row {row} is past the end","parameter":"row","hint":"total is {} data rows"}}"#,
                window.total
            ),
        );
    };
    let value = cells.get(slot).cloned().unwrap_or_default();
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"row":{row},"column":{},"value":{},"key":{},"total":{}}}"#,
            json_str(column),
            json_str(&value),
            json_str(&match window.keys.first() {
                Some(csvx_core::workbook::RowId::Base(i)) => format!("b:{i}"),
                Some(csvx_core::workbook::RowId::Virtual(i)) => format!("v:{i}"),
                None => String::new(),
            }),
            window.total
        ),
    )
}

/// 某个格子在**当前编辑之后**的值；读不到（列名不存在、行越界）就返回 `None`。
///
/// 只用于「不带 expect 的写被允许，但要说出它盖掉了什么」——所以失败时保持沉默，
/// 不因为一个提示把写请求本身弄失败。
fn current_cell(
    path: &Path,
    delimiter: Delimiter,
    row: u64,
    column: &str,
) -> io::Result<Option<String>> {
    let sheet = csvx_core::sheet::Sheet::open(path, csvx_core::sheet::ReadOptions { delimiter })?;
    let columns = sheet.columns()?;
    let Some(slot) = columns.iter().position(|name| name == column) else {
        return Ok(None);
    };
    let window = sheet.window(row, 1)?;
    Ok(window
        .rows
        .first()
        .and_then(|cells| cells.get(slot).cloned()))
}

/// `POST /journal-discard?path=…` —— **丢弃**这张表的编辑记录（journal / redo / 分组边界全删）。
///
/// 这是不可逆的破坏性动作，只有当界面确认「这条记录看起来不属于这张表」时才该被点到；
/// 响应里如实说删掉了多少条编辑，让用户知道丢了什么。
fn journal_discard(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let ops = Journal::load(&Journal::sidecar(&path))
        .map(|journal| journal.len())
        .unwrap_or(0);
    for sidecar in [
        Journal::sidecar(&path),
        Journal::redo_sidecar(&path),
        Journal::blocks_sidecar(&path),
    ] {
        match std::fs::remove_file(&sidecar) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return respond_json(
                    stream,
                    500,
                    &format!(r#"{{"error":{}}}"#, json_str(&write_failure(&sidecar, &e))),
                )
            }
        }
    }
    respond_json(
        stream,
        200,
        &format!(r#"{{"path":{},"discarded":{}}}"#, json_str(&rel), ops),
    )
}

/// `GET /journal?path=t.csv` — what is pending, and what could be undone.
///
/// A front-end shows an undo stack; this is the stack. Each operation carries its
/// human description (1-based rows, the same text the CLI prints), so a UI can label a
/// button without re-deriving anything.
fn journal_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let sidecar = Journal::sidecar(&path);
    let (journal, skipped, skipped_redo) = match Journal::load_reporting(&sidecar) {
        Ok(v) => {
            metrics::shared().record_journal_damage(v.1 + v.2, &path);
            v
        }
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let ops: Vec<String> = journal
        .ops()
        .iter()
        .map(|op| {
            format!(
                r#"{{"tag":{},"description":{}}}"#,
                json_str(op.tag()),
                json_str(&op.describe())
            )
        })
        .collect();
    let redo: Vec<String> = journal
        .redo_ops()
        .iter()
        .map(|op| {
            format!(
                r#"{{"tag":{},"description":{}}}"#,
                json_str(op.tag()),
                json_str(&op.describe())
            )
        })
        .collect();
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"path":{},"stamp":{},"operations":[{}],"count":{},"redo":[{}],"redoCount":{},"canUndo":{},"canRedo":{},"damaged":{{"operations":{skipped},"redo":{skipped_redo}}}}}"#,
            json_str(&rel),
            json_str(&journal_stamp(&path)),
            ops.join(","),
            journal.len(),
            redo.join(","),
            journal.redo_len(),
            !journal.is_empty(),
            journal.redo_len() > 0
        ),
    )
}

fn capabilities_endpoint(stream: &mut TcpStream) -> io::Result<()> {
    let reads_json: Vec<String> = READ_ROUTES.iter().map(|r| json_str(r)).collect();
    let writes_json: Vec<String> = WRITE_ROUTES.iter().map(|w| json_str(w)).collect();
    let actions: Vec<String> = EDIT_ACTIONS.iter().map(|a| json_str(a)).collect();
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"version":{},"duckdb":{},"strictParams":{},"engines":["native","sql"],"engineParam":["/groupby","/chart","/pivot","/lookup","/concat"],"applyEdits":[{}],"reads":[{}],"pathRequired":[{}],"writes":[{}],"editActions":[{}],"limits":{{"rowsPerRequest":{MAX_ROWS_PER_REQUEST},"columnsProjection":true,"horizontalPaging":true,"queryRows":10000,"querySeconds":{}}},"writeGuards":["expect=compare-and-set","stamp=journal-precondition"],"caches":["parquet"],"notes":{}}}"#,
            json_str(env!("CARGO_PKG_VERSION")),
            engine::sql_available(),
            strict_params(),
            APPLY_EDIT_ROUTES
                .iter()
                .map(|r| json_str(r))
                .collect::<Vec<_>>()
                .join(","),
            reads_json.join(","),
            PATH_REQUIRED.iter().map(|r| json_str(r)).collect::<Vec<_>>().join(","),
            writes_json.join(","),
            actions.join(","),
            query_timeout_ms() / 1000,
            json_str(
                "rows are 1-based; columns= narrows a window; expect= refuses a write unless the cell still holds that value (409)"
            )
        ),
    )
}

/// `POST /job?action=cancel&id=…` — stop a job, or say honestly that it cannot stop.
///
/// A job only claims to be cancellable when its worker actually checks the flag: the
/// export loop does, DuckDB statements do not. Returning 409 for those is the truthful
/// answer; flipping a status label while the work continues would be worse than no
/// cancel button at all.
fn job_cancel(
    stream: &mut TcpStream,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let Some(id) = params.get("id") else {
        return bad_request(
            stream,
            "id is required",
            "id",
            "cancel the job id returned by a write endpoint",
        );
    };
    match jobs.cancel(id) {
        csvx_core::jobs::CancelOutcome::Cancelling => respond_json(
            stream,
            202,
            &format!(
                r#"{{"job":{},"state":"cancelling","hint":{}}}"#,
                json_str(id),
                json_str(
                    "the worker stops at its next check; poll /job until it reports cancelled"
                )
            ),
        ),
        csvx_core::jobs::CancelOutcome::Finished(state) => respond_json(
            stream,
            200,
            &format!(
                r#"{{"job":{},"state":{},"hint":{}}}"#,
                json_str(id),
                json_str(state.as_str()),
                json_str("the job already finished; nothing was stopped")
            ),
        ),
        csvx_core::jobs::CancelOutcome::NotCancellable => respond_json(
            stream,
            409,
            &format!(
                r#"{{"error":"this job cannot be cancelled","parameter":"action","hint":{}}}"#,
                json_str("wait for it to finish, or stop the server (SIGTERM waits five seconds)")
            ),
        ),
        csvx_core::jobs::CancelOutcome::Unknown => respond_json(
            stream,
            404,
            &format!(
                r#"{{"error":"unknown job","parameter":"id","hint":{}}}"#,
                json_str("ids come from a 202 response; /jobs lists the live ones")
            ),
        ),
    }
}

fn job_status(
    stream: &mut TcpStream,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let Some(id) = params.get("id") else {
        return bad_request(
            stream,
            "id is required",
            "id",
            "poll the job id returned by a write endpoint",
        );
    };
    match jobs.status(id) {
        Some(status) => respond_json(stream, 200, &job_json(&status)),
        None => respond_json(
            stream,
            404,
            &format!(
                r#"{{"error":"unknown job","parameter":"id","hint":{}}}"#,
                json_str("ids come from a 202 response; /jobs lists the live ones")
            ),
        ),
    }
}

fn job_list(stream: &mut TcpStream, jobs: &JobRegistry) -> io::Result<()> {
    let items: Vec<String> = jobs.list().iter().map(job_json).collect();
    respond_json(stream, 200, &format!(r#"{{"jobs":[{}]}}"#, items.join(",")))
}

fn job_json(status: &csvx_core::jobs::JobStatus) -> String {
    let fraction = match status.fraction() {
        Some(f) => format!("{:.3}", f),
        None => "null".to_string(),
    };
    format!(
        r#"{{"id":{},"kind":{},"state":{},"cancellable":{},"phase":{},"progress":{},"total":{},"fraction":{},"elapsed":{},"output":{},"error":{},"messages":[{}]}}"#,
        json_str(&status.id),
        json_str(&status.kind),
        json_str(status.state.as_str()),
        status.cancellable,
        json_str(&status.phase),
        status.progress,
        status.total,
        fraction,
        status.elapsed_secs(),
        match &status.output {
            Some(p) => json_str(&p.to_string_lossy()),
            None => "null".to_string(),
        },
        match &status.error {
            Some(e) => json_str(e),
            None => "null".to_string(),
        },
        status
            .messages
            .iter()
            .map(|m| json_str(m))
            .collect::<Vec<_>>()
            .join(",")
    )
}

/// Resolve an output path inside the root, creating nothing yet: the caller
/// writes there. Refuses paths that leave the root.
fn resolve_out(root: &Path, params: &HashMap<String, String>, key: &str) -> Option<PathBuf> {
    let rel = params.get(key)?.trim_start_matches(['/', '\\']).to_string();
    if rel.is_empty() {
        return None;
    }
    let candidate = root.join(&rel);
    // The file may not exist yet, so canonicalise the parent directory instead.
    // Normalising `./` here matters: /concat?dir=sub&out=./sub/out.csv must still
    // recognise the output as a member of `sub` and exclude it from its own inputs.
    let parent = candidate.parent()?.canonicalize().ok()?;
    if !parent.starts_with(root) {
        return None;
    }
    Some(parent.join(candidate.file_name()?))
}

fn start_split(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let Some(output) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let splits: usize = params
        .get("splits")
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    let format = match params.get("format").map(String::as_str) {
        Some("zst") | None => CompressFormat::Zstd,
        Some("gz") => CompressFormat::Gzip,
        Some("bz2") => CompressFormat::Bzip2,
        Some("xz") => CompressFormat::Xz,
        Some("zip") => CompressFormat::Zip,
        Some("none") => CompressFormat::None,
        Some(other) => {
            return respond_json(
                stream,
                400,
                &format!(
                    r#"{{"error":{},"parameter":"format","hint":{}}}"#,
                    json_str(&format!("unknown format {other}")),
                    json_str("formats: none, gz, zst, bz2, xz, zip")
                ),
            )
        }
    };

    // Same write rule as the CLI: an existing archive is refused unless the caller says
    // `overwrite=1` (the interface's 「替换已有归档」 button). `/split` used to replace it silently.
    let overwrite = matches!(
        params.get("overwrite").map(String::as_str),
        Some("1") | Some("true")
    );
    if output.exists() && !overwrite {
        return respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":{},"parameter":"out","hint":{}}}"#,
                json_str(&format!(
                    "{} already exists; refusing to overwrite it",
                    output.display()
                )),
                json_str("换一个输出名，或在界面点「替换已有归档」"),
            ),
        );
    }

    // `size=` splits by a byte budget instead of a block count: the CLI's `--size`, and the
    // one route through which 「每个分卷不超过 X MB」 becomes possible in the interface.
    let max_bytes: Option<u64> = match params.get("size") {
        None => None,
        Some(raw) => match raw.trim().parse::<u64>() {
            Ok(n) if n > 0 => Some(n),
            _ => {
                return respond_json(
                    stream,
                    400,
                    &format!(
                        r#"{{"error":{},"parameter":"size","hint":{}}}"#,
                        json_str(&format!(
                            "size must be a positive number of bytes, got {raw}"
                        )),
                        json_str("按大小拆分请给字节数，例如 size=1048576 表示每卷 1 MB"),
                    ),
                )
            }
        },
    };

    let threads: usize = params
        .get("threads")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .max(1);
    let config = SplitConfig {
        input,
        output: Some(output),
        splits,
        max_bytes,
        compress_format: format,
        compress_level: params
            .get("level")
            .and_then(|v| v.parse().ok())
            .unwrap_or(3),
        buf_mb: 32,
        columns_file: None,
        delimiter: delimiter(params),
        sort_column: None,
        sort_descending: false,
    };

    let id = jobs.submit("split", move |tx| run_split_threads(config, threads, tx));
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

fn start_merge(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let Some(output) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    // The inverse of `/split` follows the same write rule: an existing CSV is refused unless
    // the caller sends `overwrite=1` (the interface's inline 「替换已有文件」 action).
    let overwrite = matches!(
        params.get("overwrite").map(String::as_str),
        Some("1") | Some("true")
    );
    if output.exists() && !overwrite {
        return respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":{},"parameter":"out","hint":{}}}"#,
                json_str(&format!(
                    "{} already exists; refusing to overwrite it",
                    output.display()
                )),
                json_str("换一个输出名，或在界面点「替换已有文件」"),
            ),
        );
    }

    // `chunks=` refuses an archive that does not hold that many chunks; a gap check already
    // proves the numbering is contiguous, this catches a re-split glued onto an older one.
    let expect_chunks: Option<usize> = match params.get("chunks").and_then(|v| v.parse().ok()) {
        Some(0) => {
            return bad_request(
                stream,
                "分卷数必须大于 0",
                "chunks",
                "chunks 给一个大于 0 的数，例如 chunks=3",
            );
        }
        other => other,
    };

    let id = jobs.submit("merge", move |tx| {
        match merge_archive_expecting(&input, &output, expect_chunks, &tx) {
            Ok(report) => {
                tx.send(ProgressEvent::Info(format!(
                    "merged {} chunk(s), {} records",
                    report.chunks, report.records
                )))
                .ok();
                tx.send(ProgressEvent::Finished {
                    output: report.output,
                })
                .ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(e.to_string())).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// Split → merge → byte compare, as a job. The same proof `csvx verify` prints, exposed so
/// the export dialog's opt-in checkbox can report a real result instead of a forecast.
fn start_verify(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let splits: usize = match params.get("splits").and_then(|v| v.parse::<usize>().ok()) {
        Some(0) => {
            return bad_request(
                stream,
                "分卷数必须大于 0",
                "splits",
                "splits 给一个大于 0 的数，例如 splits=5",
            );
        }
        value => value.unwrap_or(5),
    };
    let delimiter = delimiter(params);

    let id = jobs.submit("verify", move |tx| {
        let work = std::env::temp_dir().join(format!(
            "csvx_verify_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        if let Err(e) = std::fs::create_dir_all(&work) {
            // Reuse the already-classified refusal sentence: the failure is the temp dir,
            // not the verification, and the interface maps this one to a Chinese next step.
            tx.send(ProgressEvent::Error(format!(
                "cannot create a temp dir: {e}"
            )))
            .ok();
            return;
        }
        let archive = work.join("verify.tar");
        let merged = work.join("merged.csv");
        let config = SplitConfig {
            input: input.clone(),
            output: Some(archive.clone()),
            splits,
            max_bytes: None,
            compress_format: CompressFormat::Zstd,
            compress_level: 3,
            buf_mb: 8,
            columns_file: None,
            delimiter,
            sort_column: None,
            sort_descending: false,
        };
        if let Err(message) = crate::run_split_and_wait(config, 1, true) {
            std::fs::remove_dir_all(&work).ok();
            tx.send(ProgressEvent::Error(message)).ok();
            return;
        }
        let report = match csvx_core::merge::merge_archive(&archive, &merged, &tx) {
            Ok(report) => report,
            Err(e) => {
                std::fs::remove_dir_all(&work).ok();
                tx.send(ProgressEvent::Error(format!("拼回失败：{e}"))).ok();
                return;
            }
        };
        match crate::commands::dedupe::files_differ(&input, &merged) {
            Ok(None) => {
                tx.send(ProgressEvent::Info(format!(
                    "校验通过：拼回的 CSV 与源文件逐字节相同（{} 行）",
                    // `records` includes the header; the export line counts data rows.
                    report.records.saturating_sub(1)
                )))
                .ok();
            }
            Ok(Some((at, left, right))) => {
                tx.send(ProgressEvent::Info(format!(
                    "校验失败：第 {at} 字节起不同（源 {left} 字节，拼回 {right} 字节）"
                )))
                .ok();
            }
            Err(e) => {
                std::fs::remove_dir_all(&work).ok();
                tx.send(ProgressEvent::Error(format!("无法比较文件：{e}")))
                    .ok();
                return;
            }
        }
        std::fs::remove_dir_all(&work).ok();
        tx.send(ProgressEvent::Finished { output: input }).ok();
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// Per-column profile: empties, distinct counts, numeric summary.
fn analyze(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let cap: usize = params
        .get("distinctCap")
        .and_then(|v| v.parse().ok())
        .unwrap_or(profile::DEFAULT_DISTINCT_CAP)
        .max(1);
    let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
    drop(rx);
    // `apply-edits=1` profiles the edited sheet; the temp file lives until the answer is built.
    let materialised = if params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
        || csvx_core::sheet::has_edits(&path)
    {
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        match csvx_core::sheet::materialize(&path, &read, &tx) {
            Ok(m) => Some(m),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    } else {
        None
    };
    let source: std::path::PathBuf = materialised
        .as_ref()
        .map(|m| m.path().to_path_buf())
        .unwrap_or_else(|| path.clone());
    match profile::profile(&source, delimiter(params), cap, &tx) {
        Ok(cols) => {
            let items: Vec<String> = cols
                .iter()
                .map(|c| {
                    let numeric = match &c.numeric {
                        Some(n) => format!(
                            r#"{{"count":{},"min":{},"max":{},"sum":{},"mean":{},"median":{}}}"#,
                            n.count,
                            n.min,
                            n.max,
                            n.sum,
                            n.mean,
                            match n.median {
                                Some(m) => m.to_string(),
                                None => "null".to_string(),
                            }
                        ),
                        None => "null".to_string(),
                    };
                    let top: Vec<String> = c
                        .top
                        .iter()
                        .map(|(v, n)| format!(r#"[{},{}]"#, json_str(v), n))
                        .collect();
                    format!(
                        r#"{{"name":{},"rows":{},"ragged":{},"empty":{},"nonEmpty":{},"distinct":{},"distinctTruncated":{},"numeric":{},"mixedTypes":{},"top":[{}]}}"#,
                        json_str(&c.name),
                        c.rows,
                        c.ragged,
                        c.empty,
                        c.non_empty,
                        c.distinct,
                        c.distinct_truncated,
                        numeric,
                        c.mixed_types,
                        top.join(",")
                    )
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(r#"{{"columns":[{}]}}"#, items.join(",")),
            )
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Deduplicate into `out` as a background job.
fn start_dedupe(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let keys: Vec<String> = params
        .get("by")
        .map(|raw| raw.split(',').map(|s| s.trim().to_string()).collect())
        .unwrap_or_default();
    let max_keys: usize = params
        .get("maxKeys")
        .and_then(|v| v.parse().ok())
        .unwrap_or(dedupe::DEFAULT_MAX_KEYS);
    let delimiter = delimiter(params);
    let result_path = out.clone();
    let apply_edits = params
        .get("apply-edits")
        .is_some_and(|v| v == "1" || v == "true");

    let id = jobs.submit("dedupe", move |tx| {
        note_overwrite(&tx, &out);
        // `apply-edits=1` deduplicates the edited sheet: the output is a flattened view of
        // the edits, not a copy of the base file.
        let materialised = if apply_edits {
            let read = csvx_core::sheet::ReadOptions { delimiter };
            match csvx_core::sheet::materialize(&input, &read, &tx) {
                Ok(m) => Some(m),
                Err(e) => {
                    tx.send(ProgressEvent::Error(e.to_string())).ok();
                    return;
                }
            }
        } else {
            None
        };
        let source: std::path::PathBuf = materialised
            .as_ref()
            .map(|m| m.path().to_path_buf())
            .unwrap_or_else(|| input.clone());
        match dedupe::dedupe(&source, delimiter, &keys, &out, max_keys, &tx) {
            Ok(summary) => {
                tx.send(ProgressEvent::Info(format!(
                    "kept {} of {} rows",
                    summary.kept, summary.scanned
                )))
                .ok();
                tx.send(ProgressEvent::Finished {
                    output: result_path,
                })
                .ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(write_failure(&out, &e))).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// Report the pending edits for a file (GET /edit).
fn edit_state(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    // Same shape as GET /columns: the route shares one parameter list with its write side.
    // A GET that looks like an edit but only reports state is the worse kind of silence.
    if let Some(name) = write_only_param("/edit")
        .iter()
        .find(|k| params.contains_key(**k))
    {
        return bad_request(
            stream,
            &format!("{name} is a POST /edit parameter"),
            name,
            "GET /edit reports the journal; POST /edit writes an operation",
        );
    }
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let sidecar = Journal::sidecar(&path);
    let journal = match Journal::load(&sidecar) {
        Ok(j) => j,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let logical_rows = workbook::logical_rows(&path, journal.ops()).unwrap_or(0);
    let ops: Vec<String> = journal
        .ops()
        .iter()
        .map(|op| {
            format!(
                r#"{{"op":{},"description":{}}}"#,
                json_str(op.tag()),
                json_str(&op.describe())
            )
        })
        .collect();
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"path":{},"journal":{},"operations":{},"logicalRows":{},"ops":[{}]}}"#,
            json_str(&params.get("path").cloned().unwrap_or_default()),
            json_str(&sidecar.to_string_lossy()),
            journal.len(),
            logical_rows,
            ops.join(",")
        ),
    )
}

/// Record an edit (POST /edit?action=...), or start the export job.
/// The write actions `POST /edit` accepts.
///
/// One list, two places: the "action is required" hint and the "unknown action" hint.
/// They used to be written separately and disagreed — each omitted different actions,
/// so the error text could not be trusted as a description of the endpoint.
const EDIT_ACTIONS: &[&str] = &[
    "set",
    "set-many",
    "transaction",
    "insert",
    "insert-after-key",
    "insert-before-key",
    "delete",
    "delete-where",
    "replace",
    "copy",
    "fill",
    "insert-column",
    "split-column",
    "formula",
    "set-formula",
    "drop",
    "rename",
    "undo",
    "redo",
    "export",
];

fn edit_preview_json(preview: &csvx_core::ops::EditPreview) -> String {
    let ranges: Vec<String> = preview
        .affected_ranges
        .iter()
        .map(|(start, end)| format!("[{start},{end}]"))
        .collect();
    format!(
        r#"{{"op":"transaction-preview","operations":{},"rows":{},"rowsAfter":{},"rowDelta":{},"affectedRows":{},"affectedRanges":[{}],"ruleOperations":{},"structuralOperations":{},"columns":{},"journalBytes":{},"journalHash":{},"atomic":true,"wouldApply":{},"applied":0}}"#,
        preview.operations,
        preview.rows_before,
        preview.rows_after,
        preview.row_delta,
        preview.affected_rows(),
        ranges.join(","),
        preview.rule_operations,
        preview.structural_operations,
        preview.columns,
        preview.journal_bytes,
        json_str(&preview.journal_hash),
        preview.operations
    )
}

fn journal_mtime_seconds(sidecar: &Path) -> u64 {
    std::fs::metadata(sidecar)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn base_mtime_seconds(path: &Path) -> u64 {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// journal 里引用了这张表**从来没有过**的列或行——这是「确定错」，可以拦。
///
/// 与 `journal_is_stale` 的分工：mtime 先后只是**可能错**（同步工具同内容重存也会变新），
/// 那种情况只能提示；只有这里判出来的才是真正写入会落错地方。
fn journal_conflict(
    path: &Path,
    delimiter: Delimiter,
    journal: &Journal,
) -> io::Result<Option<String>> {
    let base_rows = csvx_core::workbook::logical_rows(path, &[])?;
    let base_header = csvx_core::workbook::base_header(path, delimiter)?;
    // 行数/列名都以「journal 应用之后」的状态为准：journal 自己插入的行是合法的编辑目标
    // （12-17 实测的假阳性：底稿 2 行 + journal 插了第 3 行，却被按底稿 2 行判成「第 3 行不存在」）。
    let (applied_columns, applied_rows) =
        match csvx_core::sheet::Sheet::open(path, csvx_core::sheet::ReadOptions { delimiter }) {
            Ok(sheet) => (
                sheet.columns().unwrap_or_default(),
                sheet.rows().unwrap_or(base_rows),
            ),
            Err(_) => (Vec::new(), base_rows),
        };
    let row_limit = base_rows.max(applied_rows);
    // 名字只要在 journal 里出现过（新增/改名/拆分产物）就算「有过」，避免顺序造成的误判。
    let mut known: Vec<String> = base_header;
    let add_known = |name: &str, known: &mut Vec<String>| {
        if !known.iter().any(|existing| existing == name) {
            known.push(name.to_string());
        }
    };
    for op in journal.ops() {
        match op {
            Op::AddColumn { name, .. } | Op::AddColumnAt { name, .. } => {
                add_known(name, &mut known)
            }
            Op::RenameColumn { to, .. } => add_known(to, &mut known),
            Op::SplitColumn { into, .. } => {
                for piece in into {
                    add_known(piece, &mut known);
                }
            }
            _ => {}
        }
    }
    for op in journal.ops() {
        for name in op_column_refs(op) {
            if !known.iter().any(|existing| existing == &name) {
                return Ok(Some(format!("编辑引用了列 `{name}`，这张表里没有它")));
            }
        }
    }
    for name in applied_columns {
        if !known.iter().any(|existing| existing == &name) {
            known.push(name);
        }
    }
    for op in journal.ops() {
        if let Some(top) = op_row_bound(op) {
            if row_limit == 0 || top >= row_limit {
                return Ok(Some(format!(
                    "编辑引用了第 {} 行，这张表现在只有 {} 行",
                    top + 1,
                    row_limit
                )));
            }
        }
    }
    Ok(None)
}

fn op_column_refs(op: &Op) -> Vec<String> {
    match op {
        Op::SetCell { column, .. }
        | Op::SetWhere { column, .. }
        | Op::SplitColumn { column, .. }
        | Op::FillRange { column, .. }
        | Op::PasteBlock { column, .. }
        | Op::SetColumnFormula { column, .. } => vec![column.clone()],
        Op::Substitute { column, .. } | Op::SubstituteRegex { column, .. } => {
            column.iter().cloned().collect()
        }
        Op::FillColumns { columns, .. } => columns.clone(),
        _ => Vec::new(),
    }
}

fn op_row_bound(op: &Op) -> Option<u64> {
    match op {
        Op::SetCell { row, .. } => Some(*row),
        Op::InsertRows { at, rows } => rows.is_empty().then_some(*at),
        Op::DeleteRows { at, count } => count.checked_sub(1).map(|last| at + last),
        Op::FillRange { to, .. } | Op::FillColumns { to, .. } => Some(*to),
        Op::PasteBlock { row, rows, .. } => rows.is_empty().then_some(*row),
        Op::DeleteRanges { runs } => runs
            .iter()
            .map(|(at, count)| at + count.saturating_sub(1))
            .max(),
        _ => None,
    }
}

/// journal 的 mtime 比底稿早 2 秒以上：这条编辑记录很可能**不属于这张表**（改名/落单/同名替换）。
///
/// `/sheet` 用它给横幅，`/edit` 用它**拒绝写入**——两者必须用同一个判定，
/// 否则会出现「界面说有横幅、写入却照旧」（12-17 实测的静默错位）。
fn journal_is_stale(path: &Path) -> bool {
    let sidecar = csvx_core::workbook::Journal::sidecar(path);
    match (std::fs::metadata(&sidecar), std::fs::metadata(path)) {
        (Ok(j), Ok(b)) => {
            let j_at = j.modified().ok();
            let b_at = b.modified().ok();
            match (j_at, b_at) {
                (Some(j_at), Some(b_at)) => {
                    matches!(j_at.checked_add(std::time::Duration::from_secs(2)), Some(limit) if limit < b_at)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn edit_apply(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(action) = params.get("action") else {
        return bad_request(
            stream,
            "action is required",
            "action",
            &EDIT_ACTIONS.join("|"),
        );
    };
    if params.contains_key("preview") && action != "transaction" {
        return bad_request(
            stream,
            "preview is only supported by action=transaction",
            "preview",
            "POST /edit?action=transaction&ops=...&preview=1",
        );
    }
    let sidecar = Journal::sidecar(&path);
    let journal = match Journal::load(&sidecar) {
        Ok(j) => j,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    // **陈旧 journal 时拒绝写入**（12-17 夜）：此前只有界面横幅，写入照旧——
    // 实测会把写给 O1 的编辑落到换过内容的同名表上（`X1,999`）。
    // 拒绝的文案**必须带出口**，而三个出口都已经存在：
    // 「编辑记录」面板列出最近 8 条 · 横幅的「丢弃这条编辑记录」调 /journal-discard · 「导出」会先物化编辑再存一份。
    // **只在「确定错」时拒绝**（12-17 白天裁决）：journal 引用了这张表**从来没有过**的列 / 行。
    // mtime 先后只拿来**提示**（`/sheet` 的横幅）：同步工具把同样内容重新保存一遍也会让 mtime 变新，
    // 那时 journal 是好的，若照旧拒绝，用户唯一的出口是**丢弃自己的编辑**——用假阳性逼人丢数据，比偶尔显示错位更糟。
    if !journal.is_empty() && journal_is_stale(&path) {
        // 判不出来就别拦：拒绝的理由必须确定。
        if let Some(reason) =
            journal_conflict(&path, delimiter(params), &journal).unwrap_or_default()
        {
            return respond_json(
                stream,
                409,
                &format!(
                    r#"{{"error":{},"parameter":"journal","reason":"journal-conflict","conflict":{},"hint":{},"journalMtime":{},"baseMtime":{}}}"#,
                    json_str("这条编辑记录引用了这张表里已经没有的内容，所以这次没有写入"),
                    json_str(&reason),
                    json_str(
                        "① 先看下面的「编辑记录」，确认这些改动是不是你做的；② 如果不要了，点上面的「丢弃这条编辑记录」（会丢掉这些改动）；③ 如果还想保住它们，先点「导出」存一份带编辑的副本，再丢弃。工具不会替你选——丢编辑是不可逆的。"
                    ),
                    journal_mtime_seconds(&sidecar),
                    base_mtime_seconds(&path),
                ),
            );
        }
    }

    // `set-many` writes every cell in one journal update: a crash leaves either all of them
    // or none, which per-edit requests cannot promise. Undo still walks one cell at a time,
    // and the response says so rather than pretending this is a transaction block.
    if action == "set-many" {
        let Some(cells) = params.get("cells").filter(|c| !c.trim().is_empty()) else {
            return bad_request(
                stream,
                "set-many needs cells",
                "cells",
                "cells=row:col:value;row:col:value (a value may contain ':' but not ';')",
            );
        };
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        let sheet = match csvx_core::sheet::Sheet::open(&path, read) {
            Ok(sheet) => sheet,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        let columns = match sheet.columns() {
            Ok(columns) => columns,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        let total = sheet.rows().unwrap_or(0);
        let mut ops = Vec::new();
        for part in cells.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let mut pieces = part.splitn(3, ':');
            let row_text = pieces.next().unwrap_or_default();
            let column = pieces.next().unwrap_or_default();
            let value = pieces.next();
            let row: u64 = match row_text.trim().parse() {
                Ok(n) if n >= 1 => n,
                _ => {
                    return bad_request(
                        stream,
                        &format!("cells entry {part:?} needs row:col:value"),
                        "cells",
                        "cells=1:city:A;2:city:B",
                    )
                }
            };
            if row > total {
                return respond_json(
                    stream,
                    404,
                    &format!(
                        r#"{{"error":{},"parameter":"cells","total":{total}}}"#,
                        json_str(&format!("row {row} is past the end ({total} rows)"))
                    ),
                );
            }
            if !columns.iter().any(|c| c == column) {
                return bad_request(
                    stream,
                    &format!("cells entry {part:?} names unknown column {column:?}"),
                    "cells",
                    &format!("available: {}", columns.join(", ")),
                );
            }
            let Some(value) = value else {
                return bad_request(
                    stream,
                    &format!("cells entry {part:?} needs row:col:value"),
                    "cells",
                    "cells=1:city:A;2:city:B",
                );
            };
            // `Op::SetCell` stores 0-based rows; the wire is 1-based, like every other row
            // number here. The `number()` helper in the single-set branch does the same.
            ops.push(Op::SetCell {
                row: row - 1,
                column: column.to_string(),
                value: value.to_string(),
            });
        }
        if ops.is_empty() {
            return bad_request(
                stream,
                "cells parsed to no operations",
                "cells",
                "cells=1:city:A",
            );
        }
        let written: Vec<Op> = ops.clone();
        let mut updated_count = 0usize;
        csvx_core::workbook::clear_blocks(&sidecar);
        let locked = csvx_core::workbook::Journal::update_locked(&sidecar, |fresh| {
            for op in &written {
                fresh.push(op.clone());
            }
            updated_count = fresh.len();
            Ok(())
        });
        return match locked {
            Ok(_) => respond_json(
                stream,
                200,
                &format!(
                    r#"{{"op":"set-many","cells":{},"operations":{},"stamp":{},"undo":"one cell per undo"}}"#,
                    ops.len(),
                    updated_count,
                    json_str(&journal_stamp(&path))
                ),
            ),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => respond_json(
                stream,
                409,
                &format!(
                    r#"{{"error":"another writer holds the journal","parameter":"action","hint":{}}}"#,
                    json_str("retry in a moment; the lock is released as soon as that edit lands")
                ),
            ),
            Err(e) => respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            ),
        };
    }

    // `transaction` is set-many's idea applied to every row-level op: the batch is
    // parsed and validated by csvx-core before anything is written, then lands in one
    // journal update. Both surfaces share that parser, so the syntax cannot drift.
    if action == "transaction" {
        let Some(raw) = params.get("ops").filter(|v| !v.trim().is_empty()) else {
            return bad_request(
                stream,
                "transaction needs ops",
                "ops",
                "ops=set:row:col:value;delete:row:count;insert:row:a,b,c",
            );
        };
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        let sheet = match csvx_core::sheet::Sheet::open(&path, read) {
            Ok(sheet) => sheet,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        let total = sheet.rows().unwrap_or(0);
        let columns = match sheet.columns() {
            Ok(columns) => columns,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        let ops = match csvx_core::workbook::parse_ops(raw, total, &columns) {
            Ok(ops) => ops,
            Err(e) => {
                let message = e.message.clone();
                return match e.kind {
                    csvx_core::workbook::TransactionErrorKind::OutOfRange => respond_json(
                        stream,
                        404,
                        &format!(
                            r#"{{"error":{},"parameter":"ops","total":{total}}}"#,
                            json_str(&message)
                        ),
                    ),
                    _ => bad_request(
                        stream,
                        &message,
                        "ops",
                        "set:row:col:value;delete:row:count;insert:row:a,b,c",
                    ),
                };
            }
        };
        if params.contains_key("preview") {
            let preview = match csvx_core::ops::preview_edit(&path, &ops, total, &columns) {
                Ok(preview) => preview,
                Err(e) => {
                    return respond_json(
                        stream,
                        422,
                        &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                    )
                }
            };
            return respond_json(stream, 200, &edit_preview_json(&preview));
        }
        let applied = match (EditApplyRequest {
            path: path.clone(),
            delimiter: delimiter(params),
            ops,
        })
        .execute()
        {
            Ok(applied) => applied,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                return respond_json(
                    stream,
                    409,
                    &format!(
                        r#"{{"error":"another writer holds the journal","parameter":"action","hint":{}}}"#,
                        json_str(
                            "retry in a moment; the lock is released as soon as that edit lands"
                        )
                    ),
                );
            }
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                );
            }
        };
        return respond_json(
            stream,
            200,
            &format!(
                r#"{{"op":"transaction","operations":{},"applied":{},"stamp":{},"atomic":true,"undo":"one op per undo"}}"#,
                applied.operations,
                applied.applied,
                json_str(&journal_stamp(&path))
            ),
        );
    }

    if action == "export" {
        let Some(out) = resolve_out(root, params, "out") else {
            return bad_out(stream);
        };
        let ops = journal.ops().to_vec();
        let delimiter = delimiter(params);
        let base = path.clone();
        let result_path = out.clone();
        // `where=` narrows the export, evaluated against the finished row so a filter
        // on a computed column behaves like the spreadsheet.
        let only = match params.get("where").filter(|w| !w.is_empty()) {
            None => None,
            Some(expr) => {
                match workbook::column_layout(&ops, &workbook::base_header(&base, delimiter)?) {
                    Ok(layout) => {
                        let columns: Vec<String> = layout.into_iter().map(|(n, _)| n).collect();
                        let spec = match csvx_core::filter::FilterSpec::parse(expr) {
                            Ok(spec) => spec,
                            Err(e) => {
                                return respond_json(
                                    stream,
                                    400,
                                    &format!(
                                        r#"{{"error":{},"parameter":"where","hint":"pass where=<column><op><value>"}}"#,
                                        json_str(&e)
                                    ),
                                )
                            }
                        };
                        let set = csvx_core::filter::FilterSet::single(spec);
                        match set.compile(&columns) {
                            Ok(compiled) => Some(compiled),
                            Err(e) => {
                                return respond_json(
                                    stream,
                                    400,
                                    &format!(
                                        r#"{{"error":{},"parameter":"where"}}"#,
                                        json_str(&io_error_text(&e))
                                    ),
                                )
                            }
                        }
                    }
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                }
            }
        };
        let id = jobs.submit_cancellable("edit-export", move |tx, cancel| {
            note_overwrite(&tx, &result_path);
            let cancel_ref = cancel.clone();
            let options = workbook::ExportOptions {
                only: only.as_ref(),
                columns: None,
                cancel: Some(&cancel_ref),
            };
            match workbook::export_selected(
                &base,
                &ops,
                &out,
                delimiter,
                csvx_core::csv_reader::QuoteStyle::Rfc4180,
                options,
                &tx,
            ) {
                Ok(summary) => {
                    tx.send(ProgressEvent::Info(format!(
                        "{} rows × {} columns",
                        summary.rows,
                        summary.columns.len()
                    )))
                    .ok();
                    tx.send(ProgressEvent::Finished {
                        output: result_path,
                    })
                    .ok();
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {
                    // A half-written export that looks complete is worse than none.
                    let _ = std::fs::remove_file(&result_path);
                    tx.send(ProgressEvent::Info("export cancelled".to_string()))
                        .ok();
                }
                Err(e) => {
                    // The job carried a bare os error; name the file and the fix instead.
                    tx.send(ProgressEvent::Error(write_failure(&result_path, &e)))
                        .ok();
                }
            }
        });
        return respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)));
    }

    if action == "undo" {
        // The same group marker the CLI uses: a transaction is undone in one step.
        let mut undone = 0usize;
        let mut last = String::new();
        let locked = csvx_core::workbook::Journal::update_locked(&sidecar, |fresh| {
            let count = csvx_core::workbook::take_block(&sidecar, fresh.len())?.unwrap_or(1);
            for _ in 0..count {
                if let Some(op) = fresh.undo() {
                    undone += 1;
                    last = op.describe();
                }
            }
            if undone > 1 {
                csvx_core::workbook::record_redo_block(&sidecar, fresh.redo_len(), undone)?;
            }
            Ok(())
        });
        let journal = match locked {
            Ok(j) => j,
            Err(e) => {
                return respond_json(
                    stream,
                    if e.kind() == std::io::ErrorKind::WouldBlock {
                        409
                    } else {
                        422
                    },
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        return match undone {
            0 => respond_json(
                stream,
                409,
                &format!(
                    // The reader sees these lines in the app, not in a terminal: say what the
                    // state is and what to do next, in the same language as the rest of the UI.
                    r#"{{"error":"还没有可撤销的改动","parameter":"action","hint":{}}}"#,
                    json_str("先改一处，再来撤销")
                ),
            ),
            count => respond_json(
                stream,
                200,
                &format!(
                    r#"{{"undone":{},"batch":{count},"operations":{}}}"#,
                    json_str(&last),
                    journal.len()
                ),
            ),
        };
    }

    if action == "redo" {
        let mut redone = 0usize;
        let mut last = String::new();
        let locked = csvx_core::workbook::Journal::update_locked(&sidecar, |fresh| {
            let count =
                csvx_core::workbook::take_redo_block(&sidecar, fresh.redo_len())?.unwrap_or(1);
            for _ in 0..count {
                if let Some(op) = fresh.redo() {
                    redone += 1;
                    last = op.describe();
                }
            }
            Ok(())
        });
        let journal = match locked {
            Ok(j) => j,
            Err(e) => {
                return respond_json(
                    stream,
                    if e.kind() == std::io::ErrorKind::WouldBlock {
                        409
                    } else {
                        422
                    },
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        return match redone {
            0 => respond_json(
                stream,
                409,
                r#"{"error":"还没有被撤销的改动","parameter":"action","hint":"先撤销一步，再来重做"}"#,
            ),
            count => respond_json(
                stream,
                200,
                &format!(
                    r#"{{"redone":{},"batch":{count},"operations":{}}}"#,
                    json_str(&last),
                    journal.len()
                ),
            ),
        };
    }

    // Rows are 1-based on the wire, the same as the CLI and the same as A1
    // references. The journal stores 0-based physical indices, so the translation
    // happens here and nowhere else.
    // Row numbers arrive 1-based and are stored 0-based; a *count* is just a count.
    let number = |name: &str| -> Option<u64> {
        params
            .get(name)
            .and_then(|v| v.parse::<u64>().ok())
            .and_then(|n| n.checked_sub(1))
    };
    let plain =
        |name: &str| -> Option<u64> { params.get(name).and_then(|v| v.parse::<u64>().ok()) };
    // `row=0` means "before the first row", which does not exist; say so instead of
    // letting it fall through to "set needs row".
    if params.get("row").is_some_and(|v| v.trim() == "0") {
        return bad_request(
            stream,
            "rows are 1-based; row 1 is the first data row",
            "row",
            "pass row=1 for the first row",
        );
    }
    // 不带 `expect` 时是「盲写」——语义允许（compare-and-set 只在带 expect 时生效），
    // 但**做了事要说出来**：如果它盖掉了别处一个不同的值，响应里点名旧值（12-16 PM 要求）。
    let mut overwrote: Option<String> = None;
    let op = match action.as_str() {
        "insert-after-key" | "insert-before-key" => {
            let Some(key) = params.get("key").filter(|k| !k.is_empty()) else {
                return bad_request(
                    stream,
                    &format!("{action} needs key"),
                    "key",
                    "key=b:12 or key=v:3 (from a previous /rows)",
                );
            };
            let Some(value) = params.get("value") else {
                return bad_request(
                    stream,
                    &format!("{action} needs value"),
                    "value",
                    "value=comma,separated,cells",
                );
            };
            let position = match csvx_core::workbook::position_of_key(
                &path,
                journal.ops(),
                delimiter(params),
                key,
            ) {
                Ok(Some(position)) => position,
                Ok(None) => {
                    return respond_json(
                        stream,
                        404,
                        &format!(
                            r#"{{"error":{},"parameter":"key"}}"#,
                            json_str(&format!("no row with key {key} any more"))
                        ),
                    )
                }
                Err(e) => {
                    return bad_request(stream, &e.to_string(), "key", "key=b:12 or key=v:3");
                }
            };
            // `after` is "the next position"; `before` is the position itself. Both are
            // resolved against the sheet as it stands now, which is why the client sends
            // a key and not a row number.
            let at = if action == "insert-after-key" {
                position + 1
            } else {
                position
            };
            Op::InsertRows {
                at,
                rows: vec![csvx_core::csv_reader::parse_csv_record(value, b',')],
            }
        }
        "set" => {
            let (Some(row), Some(column), Some(value)) =
                (number("row"), params.get("col"), params.get("value"))
            else {
                return bad_request(
                    stream,
                    "set needs row, col and value",
                    "row",
                    "row=<n>&col=<name>&value=<text>",
                );
            };
            // `expect=` makes the write compare-and-set: a client that fetched this
            // window earlier must not overwrite a value it never saw.
            if let Some(expect) = params.get("expect") {
                let sheet = match csvx_core::sheet::Sheet::open(
                    &path,
                    csvx_core::sheet::ReadOptions {
                        delimiter: delimiter(params),
                    },
                ) {
                    Ok(sheet) => sheet,
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                };
                let columns = match sheet.columns() {
                    Ok(columns) => columns,
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                };
                let Some(slot) = columns.iter().position(|c| c == column) else {
                    return bad_request(
                        stream,
                        "column not found",
                        "col",
                        &format!("available: {}", columns.join(", ")),
                    );
                };
                let actual = match sheet.window(row, 1) {
                    Ok(window) => window
                        .rows
                        .first()
                        .and_then(|cells| cells.get(slot).cloned())
                        .unwrap_or_default(),
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                };
                if actual != *expect {
                    return respond_json(
                        stream,
                        409,
                        &format!(
                            r#"{{"error":"the value changed; nothing was written","parameter":"expect","hint":{},"actual":{},"expected":{}}}"#,
                            json_str("re-read the row and retry without expect="),
                            json_str(&actual),
                            json_str(expect)
                        ),
                    );
                }
            }
            // 列名必须先在这张表**当前的表头**里存在：否则 Op::SetCell 会「成功」写入一条
            // 指向不存在列的编辑——视图和导出都不变，用户却收到 success（12-17 实测：
            // `id,city` 替换掉 `id,amount` 后，set col=amount 回答 `{"overwrote":null}` 却没改任何东西）。
            // 这里**一个字节都不写**，并把当前可见的列名带回去，用户才知道该改成什么。
            match csvx_core::sheet::Sheet::open(
                &path,
                csvx_core::sheet::ReadOptions {
                    delimiter: delimiter(params),
                },
            )
            .and_then(|sheet| sheet.columns())
            {
                Ok(columns) => {
                    if !columns.iter().any(|name| name == column) {
                        return respond_json(
                            stream,
                            400,
                            &format!(
                                r#"{{"error":{},"parameter":"col","hint":{}}}"#,
                                json_str(&format!("这张表没有名为 `{column}` 的列")),
                                json_str(&format!("当前可见的列：{}", columns.join(", ")))
                            ),
                        );
                    }
                }
                Err(e) => {
                    return respond_json(
                        stream,
                        422,
                        &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                    )
                }
            }
            // 只有「不带 expect」的写才需要点名覆盖：带 expect 的写要么一致、要么 409。
            if !params.contains_key("expect") {
                if let Ok(Some(previous)) = current_cell(&path, delimiter(params), row, column) {
                    if previous != *value {
                        overwrote = Some(previous);
                    }
                }
            }
            Op::SetCell {
                row,
                column: column.clone(),
                value: value.clone(),
            }
        }
        "delete" => {
            let (Some(row), Some(count)) = (number("row"), plain("count")) else {
                return bad_request(
                    stream,
                    "delete needs row and count",
                    "row",
                    "row=<n>&count=<k>",
                );
            };
            if count == 0 {
                return bad_request(
                    stream,
                    "count must be at least 1",
                    "count",
                    "count=<k> with k >= 1",
                );
            }
            Op::DeleteRows { at: row, count }
        }
        "insert" => {
            let Some(row) = number("row") else {
                return bad_request(stream, "插入需要行号", "row", "row=<n>&value=a,b,c");
            };
            let raw = params.get("value").cloned().unwrap_or_default();
            let cells = if raw.trim().is_empty() {
                Vec::new()
            } else {
                csvx_core::csv_reader::parse_csv_record(&raw, b',')
            };
            Op::InsertRows {
                at: row,
                rows: vec![cells],
            }
        }
        "replace" => {
            let (Some(from), Some(to)) = (params.get("from"), params.get("to")) else {
                return bad_request(
                    stream,
                    "replace needs from and to",
                    "from",
                    "from=<old>&to=<new>&col=<name>",
                );
            };
            Op::Substitute {
                column: params.get("col").cloned(),
                from: from.clone(),
                to: to.clone(),
            }
        }
        "copy" => {
            let (Some(from), Some(to)) = (params.get("from"), params.get("to")) else {
                return bad_request(stream, "复制需要 from 和 to", "from", "from=A1:B2&to=B3");
            };
            let columns = match workbook::column_layout(
                journal.ops(),
                &workbook::base_header(&path, delimiter(params))?,
            ) {
                Ok(layout) => layout.into_iter().map(|(name, _)| name).collect::<Vec<_>>(),
                Err(e) => {
                    return respond_json(
                        stream,
                        422,
                        &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                    )
                }
            };
            let (start_row, start_col, end_row, end_col) =
                match workbook::parse_a1_range(from, &columns) {
                    Ok(r) => r,
                    Err(e) => {
                        return respond_json(
                            stream,
                            400,
                            &format!(
                                r#"{{"error":{},"parameter":"from","hint":{}}}"#,
                                json_str(&e),
                                json_str("a range is A1:B10, from the sheet header")
                            ),
                        )
                    }
                };
            let (target_row, target_col) = match workbook::parse_a1(to, &columns) {
                Ok(r) => r,
                Err(e) => {
                    return respond_json(stream, 400, &format!(r#"{{"error":{}}}"#, json_str(&e)))
                }
            };
            let width = end_col - start_col + 1;
            let height = (end_row - start_row + 1) as usize;
            if width * height > workbook::MAX_BLOCK_CELLS {
                return respond_json(
                    stream,
                    400,
                    r#"{"error":"the block is too large to record as a paste","parameter":"from","hint":"use action=set with where= for bulk changes"}"#,
                );
            }
            if target_col + width > columns.len() {
                return respond_json(
                    stream,
                    400,
                    r#"{"error":"the pasted block does not fit","parameter":"to","hint":"move the target left or widen the sheet"}"#,
                );
            }
            let window = match workbook::window(
                &path,
                journal.ops(),
                start_row,
                height as u64,
                delimiter(params),
            ) {
                Ok(w) => w,
                Err(e) => {
                    return respond_json(
                        stream,
                        422,
                        &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                    )
                }
            };
            if window.rows.len() < height {
                return respond_json(
                    stream,
                    400,
                    r#"{"error":"the source range is taller than the sheet","parameter":"from","hint":"check the range against /sheet"}"#,
                );
            }
            let mut block = Vec::with_capacity(height);
            for row in &window.rows {
                let cells: Vec<String> = (0..width)
                    .map(|offset| row.get(start_col + offset).cloned().unwrap_or_default())
                    .collect();
                block.push(cells);
            }
            Op::PasteBlock {
                row: target_row,
                column: columns[target_col].clone(),
                rows: block,
            }
        }
        "insert-column" | "insertcolumn" => {
            let Some(name) = params.get("name").filter(|v| !v.is_empty()) else {
                return bad_request(
                    stream,
                    "insert-column needs name",
                    "name",
                    "name=<column>&value=<text>|formula=<expr>",
                );
            };
            let source = match (
                params.get("value").filter(|v| !v.is_empty()),
                params.get("formula").filter(|v| !v.is_empty()),
            ) {
                (Some(v), None) => ColumnSource::Literal(v.clone()),
                (None, Some(f)) => ColumnSource::Formula(f.clone()),
                _ => {
                    return bad_request(
                        stream,
                        "insert-column takes value or formula",
                        "value",
                        "value=<text> or formula=<expr>",
                    )
                }
            };
            Op::AddColumnAt {
                after: params.get("after").cloned().filter(|v| !v.is_empty()),
                name: name.clone(),
                source,
            }
        }
        "delete-where" | "deletewhere" => {
            let Some(filter) = params.get("where").cloned() else {
                return bad_request(
                    stream,
                    "delete-where needs where",
                    "where",
                    "where=<column>=<value>",
                );
            };
            let runs =
                match workbook::runs_matching(&path, journal.ops(), &filter, delimiter(params)) {
                    Ok(runs) => runs,
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                };
            if runs.is_empty() {
                return respond_json(
                    stream,
                    200,
                    r#"{"op":"dels","rows":0,"note":"nothing matched; the journal is unchanged"}"#,
                );
            }
            if runs.len() > 1_000 {
                return bad_request(
                    stream,
                    "the condition matches too many separate stretches",
                    "where",
                    "use a narrower condition, or GET /filter to export the rows you want",
                );
            }
            Op::DeleteRanges { runs }
        }
        "fill" => {
            // `cols=a,b` fills several columns as one operation; `col=a` is the old form.
            let many: Vec<String> = params
                .get("cols")
                .map(|v| {
                    v.split(',')
                        .map(str::trim)
                        .filter(|c| !c.is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let single = params.get("col").cloned();
            if many.is_empty() && single.is_none() {
                return bad_request(
                    stream,
                    "fill needs col or cols",
                    "col",
                    "col=<column> or cols=a,b",
                );
            }
            let (Some(from), Some(to)) = (
                plain("from-row").or_else(|| plain("from")),
                plain("to-row").or_else(|| plain("to")),
            ) else {
                return bad_request(
                    stream,
                    "fill needs from-row and to-row",
                    "from-row",
                    "from-row=<n>&to-row=<n>&col=a or cols=a,b",
                );
            };
            if from == 0 || to == 0 || from > to {
                return bad_request(
                    stream,
                    "from-row and to-row are 1-based, and from-row must be <= to-row",
                    "from-row",
                    "from-row=1&to-row=10",
                );
            }
            let value = params.get("value").cloned().unwrap_or_default();
            if many.is_empty() {
                Op::FillRange {
                    column: single.unwrap_or_default(),
                    from: from - 1,
                    to: to - 1,
                    value,
                }
            } else {
                Op::FillColumns {
                    columns: many,
                    from: from - 1,
                    to: to - 1,
                    value,
                }
            }
        }
        "split-column" | "splitcolumn" => {
            let (Some(column), Some(by), Some(into)) = (
                params.get("col").cloned(),
                params.get("by").cloned(),
                params.get("into").cloned(),
            ) else {
                return bad_request(
                    stream,
                    "split-column needs col, by and into",
                    "col",
                    "col=<column>&by=<separator>&into=<name,name,...>",
                );
            };
            let into: Vec<String> = into
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if into.len() < 2 {
                return bad_request(
                    stream,
                    "into needs at least two names",
                    "into",
                    "into=first,last (one name per new column)",
                );
            }
            Op::SplitColumn { column, by, into }
        }
        "set-formula" | "setformula" => {
            let (Some(column), Some(expression)) = (
                params.get("col").filter(|v| !v.is_empty()),
                params.get("value").filter(|v| !v.is_empty()),
            ) else {
                return bad_request(
                    stream,
                    "set-formula needs col and value",
                    "col",
                    "col=<existing column>&value=<expression>",
                );
            };
            // Validate before writing: a stored formula that cannot evaluate would
            // accept the request and break the next read.
            let columns = match csvx_core::workbook::base_header(&path, delimiter(params))
                .and_then(|header| csvx_core::workbook::column_layout(journal.ops(), &header))
            {
                Ok(layout) => layout.into_iter().map(|(name, _)| name).collect::<Vec<_>>(),
                Err(e) => {
                    return respond_json(
                        stream,
                        422,
                        &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                    )
                }
            };
            if let Err(message) =
                csvx_core::workbook::check_formula(expression, &columns, Some(column))
            {
                return bad_request(stream, &message, "value", "value=<expression>");
            }
            Op::SetColumnFormula {
                column: column.clone(),
                formula: expression.clone(),
            }
        }
        "formula" => {
            let (Some(name), Some(expression)) = (
                params.get("name").filter(|v| !v.is_empty()),
                params.get("value").filter(|v| !v.is_empty()),
            ) else {
                return bad_request(
                    stream,
                    "formula needs name and value",
                    "name",
                    "name=<new column>&value=<expression>",
                );
            };
            // Same write-time guard as set-formula. A new column reading itself would be
            // accepted here and then fail on every later read, which is the worst order.
            let columns = match csvx_core::workbook::base_header(&path, delimiter(params))
                .and_then(|header| csvx_core::workbook::column_layout(journal.ops(), &header))
            {
                Ok(layout) => layout.into_iter().map(|(name, _)| name).collect::<Vec<_>>(),
                Err(e) => {
                    return respond_json(
                        stream,
                        422,
                        &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                    )
                }
            };
            if let Err(message) =
                csvx_core::workbook::check_formula(expression, &columns, Some(name))
            {
                return bad_request(stream, &message, "value", "value=<expression>");
            }
            Op::AddColumn {
                name: name.clone(),
                formula: expression.clone(),
            }
        }
        "drop" => {
            let Some(name) = params.get("name") else {
                return bad_request(stream, "删除列需要 name", "name", "name=<列名>");
            };
            Op::DropColumn { name: name.clone() }
        }
        "rename" => {
            let (Some(from), Some(to)) = (params.get("from"), params.get("to")) else {
                return bad_request(
                    stream,
                    "rename needs from and to",
                    "from",
                    "from=<old>&to=<new>",
                );
            };
            Op::RenameColumn {
                from: from.clone(),
                to: to.clone(),
            }
        }
        other => {
            return respond_json(
                stream,
                400,
                &format!(
                    r#"{{"error":{},"parameter":"action","hint":{}}}"#,
                    json_str(&format!("unknown action {other}")),
                    json_str(&EDIT_ACTIONS.join("|"))
                ),
            )
        }
    };

    // Push and save under the journal's lock: two tabs editing at once must not lose an
    // edit to a last-write-wins rename. The CLI already does this; the server did not.
    let written = op.clone();
    csvx_core::workbook::clear_blocks(&sidecar);
    // `stamp=` is a compare-and-set on the whole journal: a client that read the sheet, made
    // two edits and saw one land can send the second with the old stamp and get 409 instead of
    // appending on top of a state it never saw.
    let expected_stamp = params.get("stamp").cloned();
    let mut stale_with: Option<String> = None;
    match csvx_core::workbook::Journal::update_locked(&sidecar, |fresh| {
        if let Some(expected) = &expected_stamp {
            let current = journal_stamp(&path);
            if &current != expected {
                stale_with = Some(current);
                return Err(std::io::Error::other(
                    "the journal changed since that stamp",
                ));
            }
        }
        fresh.push(written.clone());
        Ok(())
    }) {
        Ok(updated) => respond_json(
            stream,
            200,
            &format!(
                r#"{{"op":{},"description":{},"operations":{},"stamp":{},"overwrote":{}}}"#,
                json_str(op.tag()),
                json_str(&op.describe()),
                updated.len(),
                json_str(&journal_stamp(&path)),
                overwrote
                    .as_deref()
                    .map(json_str)
                    .unwrap_or_else(|| "null".to_string())
            ),
        ),
        Err(_) if stale_with.is_some() => respond_json(
            stream,
            409,
            &format!(
                r#"{{"error":"the journal changed since that stamp","parameter":"stamp","hint":{}}}"#,
                json_str(&format!(
                    "re-read /journal; current stamp is {}",
                    stale_with.clone().unwrap_or_default()
                ))
            ),
        ),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => respond_json(
            stream,
            409,
            &format!(
                r#"{{"error":"another writer holds the journal","parameter":"action","hint":{}}}"#,
                json_str("retry in a moment; the lock is released as soon as that edit lands")
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Group and aggregate, returning the result directly (not a file).
///
/// Writes to a rate-limited cache of recent results: a dashboard polling the
/// same query should not rescan the file each refresh, and the file is small
/// (one row per group) by construction.
/// The workbook view: every sheet under the served root (GET /book).
fn book_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    // A named directory that does not exist must not silently become the served root:
    // a client asking for "/other" would get this directory's sheets and believe it.
    let scan_root: PathBuf = match params
        .get("root")
        .filter(|r| !r.trim().is_empty() && r.trim() != ".")
    {
        None => root.to_path_buf(),
        Some(requested) => {
            let candidate = root.join(requested.trim_start_matches('/'));
            if !candidate.is_dir() {
                return bad_request(
                    stream,
                    "no such directory inside the served root",
                    "root",
                    "root=. for the whole tree, or root=<subdirectory>",
                );
            }
            candidate
        }
    };
    // A malformed number is a bad request, not something to ignore: silently
    // falling back to the default would make `max=nope` look like it worked.
    let max = match params.get("max") {
        None => csvx_core::book::DEFAULT_MAX_SHEETS,
        Some(raw) => match raw.parse::<usize>() {
            Ok(value) => value,
            Err(_) => {
                return bad_request(
                    stream,
                    "max must be a number",
                    "max",
                    "pass max=<number of sheets to list>",
                )
            }
        },
    };
    match csvx_core::book::scan(&scan_root, max) {
        Ok(book) => {
            let sheets: Vec<String> = book.sheets.iter().map(|s| s.to_json()).collect();
            let unreadable: Vec<String> = book
                .unreadable
                .iter()
                .map(|(path, reason)| {
                    format!(
                        r#"{{"path":{},"error":{}}}"#,
                        json_str(&path.to_string_lossy()),
                        json_str(reason)
                    )
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"root":{},"sheets":[{}],"hidden":{},"total":{},"truncated":{},"unreadable":[{}]}}"#,
                    json_str(&scan_root.to_string_lossy()),
                    sheets.join(","),
                    book.hidden,
                    book.total,
                    book.hidden > 0,
                    unreadable.join(",")
                ),
            )
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Column metadata: names, widths, frozen columns, number formats.
fn layout_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let mut layout = match csvx_core::layout::Layout::load(&path) {
        Ok(l) => l,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };

    // A POST-shaped call carries column/key/value as query parameters here, so the
    // router stays one code path for reads and writes.
    if let Some(column) = params.get("column").filter(|v| !v.is_empty()) {
        let key = params.get("key").map(String::as_str).unwrap_or("width");
        let value = params.get("value").cloned().unwrap_or_default();
        if let Err(e) = layout.set(column, key, &value) {
            return respond_json(
                stream,
                400,
                &format!(
                    r#"{{"error":{},"parameter":"value","hint":"name, width, frozen, format"}}"#,
                    json_str(&e)
                ),
            );
        }
        if let Err(e) = layout.save(&path) {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            );
        }
    }

    let base_columns = match workbook::base_header(&path, delimiter(params)) {
        Ok(c) => c,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let journal = Journal::load(&Journal::sidecar(&path)).unwrap_or_default();
    let columns: Vec<String> = match workbook::column_layout(journal.ops(), &base_columns) {
        Ok(layout) => layout.into_iter().map(|(name, _)| name).collect(),
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let resolved = layout.resolve(&columns);
    let items: Vec<String> = resolved
        .iter()
        .zip(&columns)
        .map(|(meta, original)| meta.to_json(original))
        .collect();
    respond_json(
        stream,
        200,
        &format!(r#"{{"columns":[{}]}}"#, items.join(",")),
    )
}

/// Chart data for the client to draw (GET /chart).
fn chart_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(x) = params.get("x").filter(|v| !v.is_empty()) else {
        return bad_request(stream, "没有给 x 参数", "x", "x 用分类列，例如 x=city");
    };
    let Some(y) = params.get("y").filter(|v| !v.is_empty()) else {
        return bad_request(
            stream,
            "没有给 y 参数",
            "y",
            "y 用「列名:聚合」，例如 y=amount:sum",
        );
    };
    let spec = match csvx_core::aggregate::AggSpec::parse_list(y) {
        Ok(mut v) if !v.is_empty() => v.remove(0),
        _ => {
            return respond_json(
                stream,
                400,
                r#"{"error":"y must be one column:op measure","parameter":"y","hint":"pass y=amount:sum"}"#,
            )
        }
    };
    let kind = match csvx_core::chart::ChartKind::parse(
        params.get("type").map(String::as_str).unwrap_or("line"),
    ) {
        Ok(k) => k,
        Err(e) => return respond_json(stream, 400, &format!(r#"{{"error":{}}}"#, json_str(&e))),
    };
    let options = csvx_core::chart::ChartOptions {
        x: x.clone(),
        series: params.get("series").cloned().filter(|v| !v.is_empty()),
        y: spec,
        kind,
        sort_by_value: params
            .get("sortByValue")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false),
        descending: params
            .get("desc")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false),
        max_points: params
            .get("maxPoints")
            .and_then(|v| v.parse().ok())
            .unwrap_or(csvx_core::chart::DEFAULT_MAX_POINTS),
    };
    let engine = match engine::Engine::parse(params.get("engine").map(String::as_str).unwrap_or(""))
    {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };
    let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
    drop(rx);
    // The grid shows the edited sheet, so a chart that read the base bytes would
    // disagree with the table it is drawn next to. Apply edits whenever they exist.
    let materialised = if params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
        || csvx_core::sheet::has_edits(&path)
    {
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        match csvx_core::sheet::materialize(&path, &read, &tx) {
            Ok(m) => Some(m),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    } else {
        None
    };
    let source: std::path::PathBuf = materialised
        .as_ref()
        .map(|m| m.path().to_path_buf())
        .unwrap_or_else(|| path.clone());
    let planned = match engine::resolve(engine, &source) {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };
    metrics::shared().record_engine(planned.label());
    let result = match planned {
        engine::Engine::Sql => engine::chart_sql(&source, delimiter(params), &options, &tx),
        _ => csvx_core::chart::chart(&source, delimiter(params), &options, &tx),
    };
    match result {
        Ok(data) => respond_json(stream, 200, &data.to_json()),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Conditional formatting for a window: which cells to paint (GET /style).
fn style_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(rules_text) = params.get("rules").filter(|v| !v.is_empty()) else {
        return bad_request(
            stream,
            "rules is required",
            "rules",
            "pass rules=amount>1000:bg=red;status=late:fg=orange",
        );
    };
    let mut rules = Vec::new();
    for text in rules_text.split(';').filter(|s| !s.trim().is_empty()) {
        match csvx_core::format::Rule::parse(text) {
            Ok(rule) => rules.push(rule),
            Err(e) => {
                return respond_json(stream, 400, &format!(r#"{{"error":{}}}"#, json_str(&e)))
            }
        }
    }
    let Some(start) = number_param(stream, params, "start", 0)? else {
        return Ok(());
    };
    let Some(count) = number_param(stream, params, "count", 100)? else {
        return Ok(());
    };
    let count = count.min(MAX_ROWS_PER_REQUEST);
    let sidecar = Journal::sidecar(&path);
    let journal = match Journal::load(&sidecar) {
        Ok(j) => j,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    match csvx_core::format::styled_window(
        &path,
        journal.ops(),
        &rules,
        start,
        count,
        delimiter(params),
    ) {
        Ok(cells) => {
            let body: Vec<String> = cells.iter().map(|c| c.to_json()).collect();
            let rule_text: Vec<String> = rules.iter().map(|r| r.to_json()).collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"start":{start},"count":{count},"cells":[{}],"rules":[{}]}}"#,
                    body.join(","),
                    rule_text.join(",")
                ),
            )
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Pivot a sheet into a rows × columns matrix (GET /pivot).
fn pivot_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    cache: &ResultCache,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(rows) = params.get("rows").filter(|v| !v.is_empty()) else {
        return bad_request(
            stream,
            "rows is required",
            "rows",
            "pass rows=<column[,column]>",
        );
    };
    let Some(values) = params.get("values").filter(|v| !v.is_empty()) else {
        return bad_request(
            stream,
            "values is required",
            "values",
            "pass values=column:sum[,column:count]",
        );
    };
    let specs = match csvx_core::aggregate::AggSpec::parse_list(values) {
        Ok(v) => v,
        Err(e) => return respond_json(stream, 400, &format!(r#"{{"error":{}}}"#, json_str(&e))),
    };
    let row_columns: Vec<String> = rows.split(',').map(|k| k.trim().to_string()).collect();
    let columns = params.get("cols").cloned().filter(|v| !v.is_empty());
    let qualify = params
        .get("qualify")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(true);
    let max_columns: usize = params
        .get("maxColumns")
        .and_then(|v| v.parse().ok())
        .unwrap_or(csvx_core::pivot::DEFAULT_MAX_COLUMNS);
    let max_cells: usize = params
        .get("maxCells")
        .and_then(|v| v.parse().ok())
        .unwrap_or(csvx_core::pivot::DEFAULT_MAX_CELLS);

    let delimiter = delimiter(params);
    let options = csvx_core::pivot::PivotOptions {
        rows: row_columns.clone(),
        columns: columns.clone(),
        values: specs.clone(),
        order_by: None,
        descending: false,
        qualify_names: qualify,
        max_columns,
        max_cells,
    };
    let engine = match engine::Engine::parse(params.get("engine").map(String::as_str).unwrap_or(""))
    {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };
    // Same contract as `/groupby` and `/chart`: an edited sheet is what the grid shows,
    // so the pivot must describe that sheet, and the journal fingerprint keeps an old
    // answer from being served after an edit.
    let apply_edits = params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
        || csvx_core::sheet::has_edits(&path);
    let stamp = Stamp::journal(&path);
    let cache_key = format!(
        "pivot|{rows}|{}|{values}|{qualify}|{max_columns}|{max_cells}|{engine:?}|apply={apply_edits}|{}:{}",
        columns.clone().unwrap_or_default(),
        stamp.len,
        stamp.hash
    );

    let loaded = cache.get_or_load(&path, &cache_key, delimiter, || {
        let out = std::env::temp_dir().join(format!(
            "csvs_pivot_{}_{}.csv",
            std::process::id(),
            unique_nanos()
        ));
        let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
        drop(rx);
        // `apply-edits=1` pivots the edited sheet; the temp file lives until this closure ends.
        let materialised = if apply_edits {
            let read = csvx_core::sheet::ReadOptions { delimiter };
            Some(csvx_core::sheet::materialize(&path, &read, &tx)?)
        } else {
            None
        };
        let source: std::path::PathBuf = materialised
            .as_ref()
            .map(|m| m.path().to_path_buf())
            .unwrap_or_else(|| path.clone());
        let planned = engine::resolve(engine, &source).map_err(io::Error::other)?;
        metrics::shared().record_engine(planned.label());
        if planned == engine::Engine::Sql {
            engine::pivot_sql(&source, delimiter, &out, &options, &tx)?;
        } else {
            csvx_core::pivot::pivot(&source, delimiter, &out, &options, &tx)?;
        }
        let text = std::fs::read_to_string(&out)?;
        std::fs::remove_file(&out).ok();
        // Parse with the real CSV reader, not `lines()`: a pivot column key can contain a
        // quoted newline, and splitting on lines turns one row into three.
        let mut rows = Vec::new();
        let mut columns = Vec::new();
        // The file has already been read into `text` (and removed), so parse from memory.
        let mut reader = csvx_core::csv_reader::RecordReader::new(
            std::io::BufReader::with_capacity(1024 * 1024, std::io::Cursor::new(text.clone())),
            1024 * 1024,
        );
        let mut record = Vec::new();
        while reader.next_record(&mut record).unwrap_or(false) {
            let fields = csvx_core::csv_reader::parse_csv_record_with(
                String::from_utf8_lossy(&record).trim_end_matches(['\n', '\r']),
                b',',
                csvx_core::csv_reader::QuoteStyle::Rfc4180,
            );
            if columns.is_empty() {
                columns = fields;
            } else {
                rows.push(fields);
            }
        }
        Ok(csvx_core::cache::CachedResult {
            columns,
            rows,
            oversized: false,
        })
    });

    match loaded {
        Ok(result) => {
            let cols: Vec<String> = result.columns.iter().map(|c| json_str(c)).collect();
            let body: Vec<String> = result
                .rows
                .iter()
                .map(|row| {
                    let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
                    format!("[{}]", cells.join(","))
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"columns":[{}],"rows":[{}],"rowKeys":{}}}"#,
                    cols.join(","),
                    body.join(","),
                    result.rows.len()
                ),
            )
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Nanosecond stamp for temp file names (unique across processes and threads).
fn unique_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn group_by(
    stream: &mut TcpStream,
    root: &Path,
    cache: &ResultCache,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(by) = params.get("by").filter(|b| !b.is_empty()) else {
        return bad_request(stream, "没有给 by 参数", "by", "by 用 <列名>");
    };
    let Some(agg) = params.get("agg").filter(|a| !a.is_empty()) else {
        return respond_json(
            stream,
            400,
            r#"{"error":"agg is required","parameter":"agg","hint":"pass agg=column:sum,column:count"}"#,
        );
    };
    let keys: Vec<String> = by.split(',').map(|k| k.trim().to_string()).collect();
    let aggs = match groupby::AggSpec::parse_list(agg) {
        Ok(a) => a,
        Err(e) => return respond_json(stream, 400, &format!(r#"{{"error":{}}}"#, json_str(&e))),
    };
    let order = params.get("order").cloned();
    let descending = params
        .get("desc")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    let max_groups: usize = params
        .get("maxGroups")
        .and_then(|v| v.parse().ok())
        .unwrap_or(groupby::DEFAULT_MAX_GROUPS);
    let engine = match engine::Engine::parse(params.get("engine").map(String::as_str).unwrap_or(""))
    {
        Ok(e) => e,
        Err(message) => return bad_request(stream, &message, "engine", "engine=auto|native|sql"),
    };

    // Reuse the query cache: the key is path+sql, so we synthesise a stable
    // pseudo-query that encodes every parameter.
    let apply_edits = params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    // `/rows` always shows the edited sheet, so an aggregate that ignored the journal
    // would answer with numbers that contradict the grid. Apply edits whenever the sheet
    // has them, and put the journal stamp in the cache key so an edit invalidates it.
    let apply_edits = apply_edits || csvx_core::sheet::has_edits(&path);
    let stamp = Stamp::journal(&path);
    let sql_key = format!(
        "groupby|{by}|{agg}|{}|{descending}|{max_groups}|{engine:?}|apply={apply_edits}|{}:{}",
        stamp.len,
        stamp.hash,
        order.clone().unwrap_or_default()
    );
    let delimiter = delimiter(params);
    let out_dir = std::env::temp_dir();

    let loaded = cache.get_or_load(&path, &sql_key, delimiter, || {
        let unique = format!(
            "csvs_group_{}_{}.csv",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let out = out_dir.join(unique);
        let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
        drop(rx);
        // `apply-edits=1` analyses the edited sheet: materialise it once, then group it.
        // The temp file lives until this closure returns.
        let materialised = if apply_edits {
            let read = csvx_core::sheet::ReadOptions { delimiter };
            Some(csvx_core::sheet::materialize(&path, &read, &tx)?)
        } else {
            None
        };
        let source: std::path::PathBuf = materialised
            .as_ref()
            .map(|m| m.path().to_path_buf())
            .unwrap_or_else(|| path.clone());
        let options = groupby::GroupOptions {
            keys: keys.clone(),
            aggregates: aggs.clone(),
            order_by: order.clone(),
            descending,
            max_groups,
        };
        let planned = engine::resolve(engine, &source).map_err(io::Error::other)?;
        metrics::shared().record_engine(planned.label());
        let summary = match planned {
            engine::Engine::Sql => engine::groupby_sql(&source, delimiter, &out, &options, &tx)?,
            _ => groupby::groupby(&source, delimiter, &out, &options, &tx)?,
        };
        let text = std::fs::read_to_string(&out)?;
        std::fs::remove_file(&out).ok();
        // Parse with the CSV reader, not lines(): a grouped key can contain a quoted
        // newline, and splitting on lines turns one row into several.
        let mut rows = Vec::new();
        let mut columns = Vec::new();
        let mut reader = csvx_core::csv_reader::RecordReader::new(
            std::io::BufReader::with_capacity(1024 * 1024, std::io::Cursor::new(text.clone())),
            1024 * 1024,
        );
        let mut record = Vec::new();
        while reader.next_record(&mut record).unwrap_or(false) {
            let fields = csvx_core::csv_reader::parse_csv_record_with(
                String::from_utf8_lossy(&record).trim_end_matches(['\n', '\r']),
                b',',
                csvx_core::csv_reader::QuoteStyle::Rfc4180,
            );
            if columns.is_empty() {
                columns = fields;
            } else {
                rows.push(fields);
            }
        }
        let _ = summary;
        Ok(csvx_core::cache::CachedResult {
            columns,
            rows,
            oversized: false,
        })
    });

    match loaded {
        Ok(result) => {
            let cols: Vec<String> = result.columns.iter().map(|c| json_str(c)).collect();
            let body: Vec<String> = result
                .rows
                .iter()
                .map(|row| {
                    let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
                    format!("[{}]", cells.join(","))
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"columns":[{}],"rows":[{}],"engine":"{}"}}"#,
                    cols.join(","),
                    body.join(","),
                    engine::resolve(engine, &path)
                        .map(|e| e.label())
                        .unwrap_or_else(|_| "native"),
                ),
            )
        }
        // "more than N groups" is the one InvalidInput this endpoint produces, and its fix is
        // a named parameter — saying "request" would send the caller looking at everything.
        Err(e)
            if e.kind() == io::ErrorKind::InvalidInput
                && e.to_string().starts_with("more than") =>
        {
            respond_json(
                stream,
                400,
                &format!(
                    r#"{{"error":{},"parameter":"maxGroups","hint":{}}}"#,
                    json_str(&io_error_text(&e)),
                    json_str("raise maxGroups, or group by a coarser key")
                ),
            )
        }
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":{},"parameter":"request"}}"#,
                json_str(&io_error_text(&e))
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Partition the file by a column into an archive, as a background job.
fn start_partition(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let Some(by) = params.get("by").filter(|b| !b.is_empty()) else {
        return bad_request(stream, "没有给 by 参数", "by", "by 用 <列名>");
    };
    let format = match params.get("format").map(String::as_str) {
        Some("zst") | None => CompressFormat::Zstd,
        Some("gz") => CompressFormat::Gzip,
        Some("bz2") => CompressFormat::Bzip2,
        Some("xz") => CompressFormat::Xz,
        Some("zip") => CompressFormat::Zip,
        Some("none") => CompressFormat::None,
        Some(other) => {
            return respond_json(
                stream,
                400,
                &format!(
                    r#"{{"error":{},"parameter":"format","hint":{}}}"#,
                    json_str(&format!("unknown format {other}")),
                    json_str("formats: none, gz, zst, bz2, xz, zip")
                ),
            )
        }
    };
    let max_partitions: usize = params
        .get("maxPartitions")
        .and_then(|v| v.parse().ok())
        .unwrap_or(partition::DEFAULT_MAX_PARTITIONS);

    let config = partition::PartitionConfig {
        input,
        output: Some(out.clone()),
        column: by.clone(),
        compress_format: format,
        compress_level: 3,
        buf_mb: 64,
        delimiter: delimiter(params),
        max_partitions,
    };
    let apply_edits = params
        .get("apply-edits")
        .is_some_and(|v| v == "1" || v == "true");
    let id = jobs.submit("partition", move |tx| {
        let mut config = config;
        // The guard must outlive the run: dropping it deletes the materialised temp file.
        let _materialised = if apply_edits {
            // `apply-edits=1` partitions the edited sheet: the parts carry the edits.
            let read = csvx_core::sheet::ReadOptions {
                delimiter: config.delimiter,
            };
            match csvx_core::sheet::materialize(&config.input, &read, &tx) {
                Ok(materialised) => {
                    config.input = materialised.path().to_path_buf();
                    Some(materialised)
                }
                Err(e) => {
                    tx.send(ProgressEvent::Error(e.to_string())).ok();
                    return;
                }
            }
        } else {
            None
        };
        partition::run_partition(config, tx);
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// Pre-load a query into the result cache so the first scroll is already fast.
///
/// On files with quoted newlines the CSV reader falls back to a serial scan
/// (a 10 GB query then costs seconds), so a client should start warming as soon
/// as it knows the filter, not when the user scrolls.
/// Sort the whole file into `out` as a background job.
fn start_sort(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (input, _rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    let Some(out) = resolve_out(root, params, "out") else {
        return bad_out(stream);
    };
    let Some(by) = params.get("by").filter(|b| !b.is_empty()) else {
        return bad_request(stream, "没有给 by 参数", "by", "by 用 <列名>");
    };
    let descending = params
        .get("desc")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    let buf_mb: usize = params
        .get("bufMb")
        .and_then(|v| v.parse().ok())
        .unwrap_or(64);
    let delimiter = delimiter(params);
    let by_owned = by.to_string();
    let result_path = out.clone();

    // Same rule as `/copy`: an edited sheet is what the user is looking at, so the
    // sorted file must be built from it (`apply-edits=1` stays accepted).
    let apply_edits = params
        .get("apply-edits")
        .is_some_and(|v| v == "1" || v == "true")
        || csvx_core::sheet::has_edits(&input);
    let id = jobs.submit("sort", move |tx| {
        // The sorted result is a flattened view of the edits, not a copy of the base file.
        let materialised = if apply_edits {
            let read = csvx_core::sheet::ReadOptions { delimiter };
            match csvx_core::sheet::materialize(&input, &read, &tx) {
                Ok(m) => Some(m),
                Err(e) => {
                    tx.send(ProgressEvent::Error(write_failure(&out, &e))).ok();
                    return;
                }
            }
        } else {
            None
        };
        let source: std::path::PathBuf = materialised
            .as_ref()
            .map(|m| m.path().to_path_buf())
            .unwrap_or_else(|| input.clone());
        match csvx_core::sort::external_sort(
            &source, &out, &by_owned, descending, delimiter, buf_mb, &tx,
        ) {
            // A job only reaches `done` on Finished; without this it would stay
            // "running" forever even though the file is already complete.
            Ok(()) => {
                tx.send(ProgressEvent::Finished {
                    output: result_path,
                })
                .ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(e.to_string())).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// `POST /parquet?path=REL` — build the columnar cache as a job.
///
/// A filtered page on a wide file costs about a second even when it needs ten rows,
/// because a CSV row has to be parsed whole. With this cache the same page is a column
/// read: about ten milliseconds. The cache is a sidecar (`t.csv.parquet`), never a
/// rewrite of the sheet, and it goes stale the moment the file changes.
fn start_parquet(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    if csvx_core::sql_cache::is_fresh(&path) {
        return respond_json(
            stream,
            200,
            &format!(
                r#"{{"job":null,"cached":true,"path":{},"bytes":{}}}"#,
                json_str(&rel),
                std::fs::metadata(csvx_core::sql_cache::sidecar(&path))
                    .map(|m| m.len())
                    .unwrap_or(0)
            ),
        );
    }
    let delim = delimiter(params);
    let id = jobs.submit("parquet", move |tx| {
        tx.send(ProgressEvent::PhaseStart {
            phase: "building columnar cache".into(),
            total_bytes: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
        })
        .ok();
        let columns = match csvx_core::sheet::Sheet::open(
            &path,
            csvx_core::sheet::ReadOptions { delimiter: delim },
        ) {
            Ok(sheet) => sheet.schema(64),
            Err(e) => Err(e),
        };
        let outcome = match columns {
            Ok(columns) => {
                csvx_core::sql_cache::build(&path, delim, &columns, query_timeout_ms() * 20)
            }
            Err(e) => Err(e),
        };
        match outcome {
            Ok(out) => {
                let bytes = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                tx.send(ProgressEvent::Info(format!(
                    "columnar cache ready: {bytes} bytes"
                )))
                .ok();
                tx.send(ProgressEvent::Finished { output: out }).ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(e.to_string())).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

/// `POST /index?path=REL` — build the sparse row index as a job.
///
/// Paging a file without an index pays for a full scan inside the first request. A
/// client that knows it will page a big file can call this first, watch the job, and
/// then request pages without eating the scan under a timeout.
fn start_index(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let interval = params
        .get("interval")
        .and_then(|v| v.parse().ok())
        .unwrap_or(csvx_core::index::DEFAULT_INTERVAL)
        .max(1);
    let id = jobs.submit("index", move |tx| {
        let sidecar = csvx_core::index::SparseIndex::sidecar_path(&path);
        let result = if sidecar.exists() {
            Ok((0, 0))
        } else {
            match csvx_core::index::SparseIndex::build(&path, interval) {
                Ok(index) => match index.save(&sidecar) {
                    Ok(()) => {
                        let bytes = std::fs::metadata(&sidecar).map(|m| m.len()).unwrap_or(0);
                        Ok((index.data_rows(), bytes))
                    }
                    Err(e) => Err(e),
                },
                Err(e) => Err(e),
            }
        };
        match result {
            Ok((rows, bytes)) => {
                tx.send(ProgressEvent::Info(format!(
                    "index ready: {rows} rows, {bytes} bytes"
                )))
                .ok();
                tx.send(ProgressEvent::Finished { output: sidecar }).ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(e.to_string())).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

fn start_warm(
    stream: &mut TcpStream,
    root: &Path,
    jobs: &JobRegistry,
    cache: &ResultCache,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(statement) = params.get("sql") else {
        return bad_request(
            stream,
            "没有给 sql 参数",
            "sql",
            "sql 给一条 SELECT 语句，例如 sql=SELECT count(*) FROM t",
        );
    };
    // Fail fast on a bad query instead of hiding it inside a job.
    if let Err(e) = sql::validate(statement) {
        return respond_json(stream, 400, &format!(r#"{{"error":{}}}"#, json_str(&e)));
    }
    if cache.contains(&path, statement, delimiter(params)) {
        return respond_json(stream, 200, r#"{"job":null,"cached":true}"#);
    }

    let cache = cache.clone();
    let sql_owned = statement.to_string();
    let delim = delimiter(params);
    let id = jobs.submit("warm", move |tx| {
        tx.send(ProgressEvent::PhaseStart {
            phase: "warming query".into(),
            total_bytes: 0,
        })
        .ok();
        match cache.get_or_load(&path, &sql_owned, delim, || {
            sql::collect(&path, &sql_owned, delim, cache.row_cap())
        }) {
            Ok(result) => {
                let note = if result.oversized {
                    " (prefix only)"
                } else {
                    ""
                };
                tx.send(ProgressEvent::Info(format!(
                    "materialised {} rows{note}",
                    result.total()
                )))
                .ok();
                tx.send(ProgressEvent::Finished {
                    output: path.clone(),
                })
                .ok();
            }
            Err(e) => {
                tx.send(ProgressEvent::Error(e.to_string())).ok();
            }
        }
    });
    respond_json(stream, 202, &format!(r#"{{"job":{}}}"#, json_str(&id)))
}

fn meta(stream: &mut TcpStream, root: &Path, params: &HashMap<String, String>) -> io::Result<()> {
    let (path, rel) = match resolve(root, params) {
        Some(v) => v,
        None => return bad_path(stream),
    };
    match WindowViewer::open(&path, delimiter(params)) {
        Ok(viewer) => {
            let headers = viewer.headers().unwrap_or_default();
            let headers_json: Vec<String> = headers.iter().map(|h| json_str(h)).collect();
            // Physical facts about the base file: rows, bytes, headers, encoding. `edited`
            // says a journal exists, because the row and column counts here are the file's,
            // not the edited sheet's — /rows and /columns are the edited view.
            let edited = Journal::load(&Journal::sidecar(&path))
                .map(|j| j.ops().len())
                .unwrap_or(0);
            let body = format!(
                r#"{{"path":{},"rows":{},"bytes":{},"headers":[{}],"delimiter":{},"encoding":{},"edited":{}}}"#,
                json_str(&rel),
                viewer.total_rows(),
                viewer.file_len(),
                headers_json.join(","),
                json_str(&(delimiter(params).byte() as char).to_string()),
                json_str(viewer.encoding_label()),
                edited
            );
            respond_json(stream, 200, &body)
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// A materialised copy plus the journal fingerprint it was built from.
type MaterialEntry = (Stamp, csvx_core::sheet::Materialized);
type MaterialTable = std::sync::Mutex<HashMap<String, MaterialEntry>>;

/// Materialised copies of edited sheets, at most one per source file.
///
/// SQL needs a real file, and a temp copy is discarded as soon as the journal
/// changes. Keeping exactly one is deliberate: the entry exists so paging stays
/// cheap, not so disk fills up.
fn material_cache() -> &'static MaterialTable {
    static CACHE: std::sync::OnceLock<MaterialTable> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Identity of a file, for cache invalidation.
///
/// Two caches ask the same question — "has this changed since I built it?" — so the
/// answer lives in one place. The journal is hashed (it is small and append-only);
/// the base file is not, because it can be 10 GB, and its size plus modification time
/// is enough: the base is supposed to be immutable.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Stamp {
    hash: u64,
    len: u64,
}

impl Stamp {
    /// A journal's identity: the hash of its contents, so two writes inside one
    /// timestamp tick are still distinguished.
    fn journal(path: &Path) -> Self {
        let sidecar = Journal::sidecar(path);
        let Ok(bytes) = std::fs::read(&sidecar) else {
            return Self { hash: 0, len: 0 };
        };
        Self {
            hash: fnv1a(&bytes),
            len: bytes.len() as u64,
        }
    }

    /// A base file's identity: size and modification time, without reading it.
    fn base(path: &Path) -> Self {
        match std::fs::metadata(path) {
            Ok(meta) => {
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0);
                Self {
                    hash: modified,
                    len: meta.len(),
                }
            }
            Err(_) => Self { hash: 0, len: 0 },
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Serve a window of the edited sheet (base + journal).
/// Open sheets kept across requests.
///
/// Building a pager means reading the journal, the sparse index and compiling the
/// formulas — a few milliseconds, but the viewer asks for a page on every scroll.
/// The cache key carries the journal fingerprint and the base file's size/mtime, so
/// a stale entry can never be served: it is compared before use, and rebuilt if it
/// differs. Prefer a rebuild over a wrong page.
type PagerCache = std::sync::Mutex<HashMap<PagerKey, std::sync::Arc<workbook::Pager>>>;

#[derive(Clone, PartialEq, Eq, Hash)]
struct PagerKey {
    path: String,
    journal: Stamp,
    base: Stamp,
    delimiter: String,
}

fn pager_cache() -> &'static PagerCache {
    static CACHE: std::sync::OnceLock<PagerCache> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Keep the cache small: an editor opens a handful of files, not hundreds.
const MAX_CACHED_PAGERS: usize = 8;

/// The cache key for a pager, pinned to the operations that pager was built from.
///
/// `stamp` is read from the journal file at a slightly different moment than the
/// operations themselves. When a write lands between the two reads, keying on the stamp
/// alone stored a pager built from 39 operations under the "40 operations" key, and the
/// next request served that stale page — an edited value appeared to be missing while the
/// response claimed 40 operations. The operation count in the key comes from the same
/// slice the pager is built from, so the two cannot disagree.
fn pager_key(path: &Path, journal: Stamp, delimiter: &str, ops: usize) -> PagerKey {
    PagerKey {
        path: path.to_string_lossy().to_string(),
        journal,
        base: Stamp::base(path),
        delimiter: format!("{delimiter}#{ops}"),
    }
}

fn cached_pager(
    path: &Path,
    ops: &[workbook::Op],
    delimiter: csvx_core::types::Delimiter,
    delimiter_name: &str,
) -> io::Result<std::sync::Arc<workbook::Pager>> {
    let key = pager_key(path, Stamp::journal(path), delimiter_name, ops.len());
    {
        let guard = pager_cache()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(pager) = guard.get(&key) {
            return Ok(pager.clone());
        }
    }
    let pager = std::sync::Arc::new(workbook::Pager::open(path, ops, delimiter)?);
    let mut guard = pager_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.len() >= MAX_CACHED_PAGERS {
        // Any eviction is fine: the next request rebuilds what it needs.
        if let Some(stale) = guard.keys().next().cloned() {
            guard.remove(&stale);
        }
    }
    guard.insert(key, pager.clone());
    Ok(pager)
}

fn respond_sheet_window(
    stream: &mut TcpStream,
    path: &Path,
    start: u64,
    count: u64,
    requested: u64,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    // A cached pager is reused across scrolls; the key includes the journal
    // fingerprint and the base file's stamp, so an edit invalidates it rather than
    // serving the previous page from a stale sheet.
    // Load with reporting, not silently: a journal cut off mid-write drops its last
    // operation, and a window that quietly shows the pre-edit value reads as "my edit
    // vanished". The count travels with the response so a client can say so.
    let (ops, damaged) = match Journal::load_reporting(&Journal::sidecar(path)) {
        Ok((journal, skipped, _)) => {
            metrics::shared().record_journal_damage(skipped, path);
            (journal.ops().to_vec(), skipped)
        }
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let delimiter_name = params.get("delim").cloned().unwrap_or_default();
    let pager = match cached_pager(path, &ops, delimiter(params), &delimiter_name) {
        Ok(p) => p,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let window = match pager.page(start, count) {
        Ok(w) => w,
        Err(e) => {
            return respond_json(
                stream,
                500,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let projected = match requested_columns(params) {
        None => (window.columns.clone(), window.rows.clone()),
        Some(wanted) => match project_window(&window.columns, &window.rows, &wanted) {
            Ok(pair) => pair,
            Err(e) => return bad_request(stream, &e, "columns", "columns=a,b,c"),
        },
    };
    let (display_columns, display_rows) = slice_columns(projected.0, projected.1, params);
    let row_keys = row_keys_json(&window.keys);
    let cols: Vec<String> = display_columns.iter().map(|c| json_str(c)).collect();
    let rows: Vec<String> = display_rows
        .iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
            format!("[{}]", cells.join(","))
        })
        .collect();
    let rows_count = display_rows.len();
    let frozen: Vec<String> = csvx_core::layout::Layout::load(path)
        .map(|l| {
            let count = l.frozen_prefix(&display_columns);
            display_columns
                .iter()
                .take(count)
                .map(|c| json_str(c))
                .collect()
        })
        .unwrap_or_default();
    // `format=csv` returns this window as CSV instead of JSON. It matters because `/export`
    // reads the base file: this is the only way to get an *edited* window as text.
    if params.get("format").map(String::as_str) == Some("csv") {
        return respond_window_as_csv(stream, &display_columns, &display_rows);
    }
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"start":{start},"count":{},"requested":{requested},"limit":{MAX_ROWS_PER_REQUEST},"total":{},"pastEnd":{},"columns":[{}],"frozenColumns":[{}],"rows":[{}],"rowKeys":{},"edited":true,"operations":{},"damaged":{damaged}}}"#,
            rows_count,
            window.total,
            window.total > 0 && start >= window.total,
            cols.join(","),
            frozen.join(","),
            rows.join(","),
            row_keys,
            ops.len()
        ),
    )
}

/// Render a window as CSV. Shared by the edited and pristine paths: `format=csv` must
/// mean the same thing whether or not the sheet has a journal.
fn respond_window_as_csv(
    stream: &mut TcpStream,
    columns: &[String],
    rows: &[Vec<String>],
) -> io::Result<()> {
    let mut body = String::new();
    let header: Vec<&str> = columns.iter().map(String::as_str).collect();
    body.push_str(&csvx_core::csv_reader::join_csv_line(&header, b','));
    for row in rows {
        let cells: Vec<&str> = row.iter().map(String::as_str).collect();
        body.push_str(&csvx_core::csv_reader::join_csv_line(&cells, b','));
    }
    respond_bytes(
        stream,
        200,
        "text/csv; charset=utf-8",
        "inline",
        body.as_bytes(),
    )
}

/// `GET /gate?path=data.csv&minRows=10&unique=id` runs the same quality gate as
/// the CLI and returns its JSON report; a failed gate is 200 with `passed:false`
/// because the answer is the report, not the HTTP status.
fn gate_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let Some(raw) = params.get("path").filter(|value| !value.trim().is_empty()) else {
        return bad_request(
            stream,
            "path is required",
            "path",
            "pass path=a.csv or path=subdir (inside the root)",
        );
    };
    let relative = raw.trim_start_matches(['/', '\\']).to_string();
    let candidate = root.join(relative);
    let canonical = match candidate.canonicalize() {
        Ok(canonical) if canonical.starts_with(root) => canonical,
        _ => {
            return respond_json(
                stream,
                404,
                &format!(
                    r#"{{"error":{}}}"#,
                    json_str("path is missing or outside the served directory")
                ),
            )
        }
    };
    if !canonical.is_file() && !canonical.is_dir() {
        return respond_json(
            stream,
            404,
            &format!(
                r#"{{"error":{}}}"#,
                json_str("path is not a file or directory")
            ),
        );
    }
    let path = canonical;
    let binary = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            return respond_json(
                stream,
                500,
                &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
            )
        }
    };
    let mut command = std::process::Command::new(binary);
    command.args(["gate", path.to_str().unwrap_or(""), "--json"]);
    for (param, flag) in [("minRows", "--min-rows"), ("maxEmpty", "--max-empty")] {
        if let Some(raw) = params.get(param).filter(|value| !value.trim().is_empty()) {
            let value = match raw.trim().parse::<u64>() {
                Ok(value) => value,
                Err(_) => {
                    return bad_request(
                        stream,
                        &format!("{param} must be a non-negative integer"),
                        param,
                        &format!("{param}=0"),
                    )
                }
            };
            command.args([flag, &value.to_string()]);
        }
    }
    if let Some(name) = params
        .get("unique")
        .filter(|value| !value.trim().is_empty())
    {
        command.args(["--unique", name]);
    }
    if params
        .get("uniqueGlobal")
        .is_some_and(|value| value == "1" || value == "true")
    {
        command.arg("--unique-global");
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => {
            return respond_json(
                stream,
                500,
                &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
            )
        }
    };
    if output.status.code() == Some(2) {
        let message = String::from_utf8_lossy(&output.stderr);
        return bad_request(
            stream,
            message.trim(),
            "path",
            "check path/minRows/maxEmpty/unique",
        );
    }
    if !output.status.success() && output.status.code() != Some(1) {
        let message = String::from_utf8_lossy(&output.stderr);
        return respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(message.trim())),
        );
    }
    respond_bytes(
        stream,
        200,
        "application/json; charset=utf-8",
        "inline",
        &output.stdout,
    )
}

/// `GET /report?path=data.csv&spec=spec.csv&format=md` renders the same report
/// as `csvx report`, returning the body as text (the CLI remains the writer).
fn report_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let spec_text = params.get("specText").filter(|s| !s.trim().is_empty());
    let spec_file = params.get("spec").filter(|s| !s.trim().is_empty());
    if spec_text.is_some() && spec_file.is_some() {
        return bad_request(
            stream,
            "use spec or specText, not both",
            "specText",
            "pass one inline specText or one spec file",
        );
    }
    if spec_text.is_none() && spec_file.is_none() {
        return bad_request(
            stream,
            "spec or specText is required",
            "spec",
            "pass spec=report.csv or an inline specText",
        );
    }
    let format = params
        .get("format")
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "md".to_string());
    if !matches!(format.as_str(), "md" | "html") {
        return bad_request(
            stream,
            "format 只能是 md 或 html",
            "format",
            "format 用 md 或 html",
        );
    }
    let binary = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            return respond_json(
                stream,
                500,
                &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
            )
        }
    };
    let mut command = std::process::Command::new(binary);
    command.args(["report", path.to_str().unwrap_or("")]);
    command.args(["--root", root.to_str().unwrap_or("")]);
    if let Some(lang) = params.get("lang").filter(|value| !value.trim().is_empty()) {
        let lang = lang.trim().to_ascii_lowercase();
        if !matches!(lang.as_str(), "en" | "zh") {
            return bad_request(stream, "lang 只能是 en 或 zh", "lang", "lang 用 en 或 zh");
        }
        command.args(["--lang", &lang]);
    }
    if let Some(text) = spec_text {
        command.args(["--spec-text", text]);
    } else if let Some(raw) = spec_file {
        let spec = match resolve_inside_file(root, raw) {
            Ok(spec) => spec,
            Err(error) => {
                return respond_json(
                    stream,
                    400,
                    &format!(r#"{{"error":{},"parameter":"spec"}}"#, json_str(&error)),
                )
            }
        };
        command.args(["--spec", spec.to_str().unwrap_or("")]);
    }
    command.args(["--format", &format]);
    if let Some(title) = params.get("title").filter(|title| !title.is_empty()) {
        command.args(["--title", title]);
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => {
            return respond_json(
                stream,
                500,
                &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
            )
        }
    };
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(message.trim())),
        );
    }
    let content_type = if format == "html" {
        "text/html; charset=utf-8"
    } else {
        "text/markdown; charset=utf-8"
    };
    respond_bytes(stream, 200, content_type, "inline", &output.stdout)
}

fn resolve_inside_file(root: &Path, raw: &str) -> Result<PathBuf, String> {
    let relative = raw.trim_start_matches(['/', '\\']).to_string();
    let candidate = root.join(relative);
    let canonical = candidate
        .canonicalize()
        .map_err(|_| format!("{raw} is not a readable file inside the served directory"))?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return Err(format!(
            "{raw} is outside the served directory or not a file"
        ));
    }
    Ok(canonical)
}

/// Everything a front-end needs to render the sheet chrome (GET /sheet).
/// `GET /columns?path=f.csv[&name=city][&sample=100]`
///
/// The column list a front-end renders from, and the existence check it asks before
/// drawing a column it was told about. `name` answers one question and nothing else,
/// so a client does not have to fetch 782 columns to learn that one is missing.
fn columns_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    // The spec lists one parameter list per route, so these four are declared even though
    // only POST /columns reads them. Accepting and ignoring them made a write-shaped request
    // look successful; saying so is better than silence.
    if let Some(name) = write_only_param("/columns")
        .iter()
        .find(|k| params.contains_key(**k))
    {
        return bad_request(
            stream,
            &format!("{name} is a POST /columns parameter"),
            name,
            "GET /columns only lists them; POST /columns writes a reshaped file",
        );
    }
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let sample: u64 = params
        .get("sample")
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    let request = csvx_core::ops::SchemaRequest {
        path: path.clone(),
        delimiter: delimiter(params),
        sample,
    };
    let sheet = match request.open() {
        Ok(s) => s,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };

    if let Some(name) = params.get("name") {
        let index = match sheet.column_index(name) {
            Ok(index) => index,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        let body = match index {
            Some(index) => format!(
                r#"{{"name":{},"exists":true,"index":{index}}}"#,
                json_str(name)
            ),
            None => format!(r#"{{"name":{},"exists":false}}"#, json_str(name)),
        };
        return respond_json(stream, 200, &body);
    }

    let known_kinds = ["number", "date", "text", "empty", "mixed"];
    let kind_filter: Option<String> = params.get("kind").map(|k| k.trim().to_ascii_lowercase());
    if let Some(kind) = &kind_filter {
        if !known_kinds.contains(&kind.as_str()) {
            return bad_request(
                stream,
                &format!("unknown kind '{kind}'"),
                "kind",
                &format!("one of: {}", known_kinds.join(", ")),
            );
        }
    }
    let limit: Option<usize> = match params.get("limit").and_then(|v| v.parse::<usize>().ok()) {
        Some(0) => {
            return bad_request(
                stream,
                "limit 必须大于 0",
                "limit",
                "limit 给一个大于 0 的数，例如 limit=50",
            )
        }
        other => other,
    };
    // A pristine sheet is sampled directly: 782 column shapes must not cost a 2.5 GB
    // row index. Edited sheets go through the pager, because their columns may include
    // added ones and their rows are not the base file's.
    let pristine = !csvx_core::sheet::has_edits(&path);
    let mut schema = if pristine {
        match request.sample() {
            Ok(schema) => schema,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    } else {
        match request.response(&sheet) {
            Ok(response) => response.columns,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    };
    let total_columns = schema.len();
    if let Some(kind) = &kind_filter {
        schema.retain(|column| column.kind.as_str() == kind);
    }
    let matched = schema.len();
    let shown = match limit {
        Some(limit) if limit < schema.len() => {
            schema.truncate(limit);
            limit
        }
        _ => schema.len(),
    };
    // The row count needs the sparse index, and building it is a full scan. A client
    // that has not asked for /meta yet gets `null` rather than silently paying 0.3 s.
    let rows = if pristine {
        let sidecar = csvx_core::index::SparseIndex::sidecar_path(&path);
        csvx_core::index::SparseIndex::load(&sidecar)
            .ok()
            .filter(|index| index.matches(&path))
            .map(|index| index.data_rows())
            .map(|rows| rows.to_string())
            .unwrap_or_else(|| "null".to_string())
    } else {
        sheet.rows().unwrap_or(0).to_string()
    };
    let body: Vec<String> = schema
        .iter()
        .map(|column| {
            format!(
                r#"{{"name":{},"index":{},"kind":{},"empty":{},"sampled":{},"distinct":{},"distinctCapped":{}}}"#,
                json_str(&column.name),
                column.index,
                json_str(column.kind.as_str()),
                column.empty,
                column.sampled,
                column.distinct,
                column.distinct_capped
            )
        })
        .collect();
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"path":{},"rows":{rows},"count":{},"totalColumns":{total_columns},"shown":{shown},"kindFilter":{},"columns":[{}]}}"#,
            json_str(&params.get("path").cloned().unwrap_or_default()),
            matched,
            match &kind_filter {
                Some(kind) => json_str(kind),
                None => "null".to_string(),
            },
            body.join(",")
        ),
    )
}

/// Read-only xlsx preview: the workbook is converted by the same importer the CLI
/// uses, then a window of the resulting CSV is returned. Nothing is written next to
/// the original file; the intermediate CSV lives in the OS temp dir.
/// Find/replace over the edited sheet: preview first, then one journal block.
/// One undo reverts the whole batch (the block marker tells the journal how many
/// operations belong together).
fn replace_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let find = params.get("find").map(|v| v.as_str()).unwrap_or("");
    if find.is_empty() {
        return bad_request(
            stream,
            "没有给 find 参数",
            "find",
            "find 用要替换掉的原文，value 用新值",
        );
    }
    let replacement = params.get("value").cloned().unwrap_or_default();
    let only: Vec<String> = params
        .get("columns")
        .map(|v| v.split(',').map(|c| c.trim().to_string()).collect())
        .unwrap_or_default();
    let case_sensitive = params.get("case").map(|v| v == "1").unwrap_or(false);
    let exact = params.get("exact").map(|v| v == "1").unwrap_or(false);
    let preview = params.contains_key("preview");
    let max: usize = params
        .get("max")
        .and_then(|v| v.parse().ok())
        .unwrap_or(200)
        .clamp(1, 2000);
    let sheet = match csvx_core::sheet::Sheet::open(
        &path,
        csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        },
    ) {
        Ok(sheet) => sheet,
        Err(error) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
            )
        }
    };
    let total = sheet.rows().unwrap_or(0);
    let mut ops = Vec::new();
    let mut scanned = 0u64;
    let mut truncated = false;
    let mut start = 0u64;
    while start < total {
        let window = match sheet.window(start, 1000) {
            Ok(window) => window,
            Err(error) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
                )
            }
        };
        if window.rows.is_empty() {
            break;
        }
        for (offset, row) in window.rows.iter().enumerate() {
            scanned += 1;
            for (index, column) in window.columns.iter().enumerate() {
                if !only.is_empty() && !only.iter().any(|name| name == column) {
                    continue;
                }
                let Some(original) = row.get(index) else {
                    continue;
                };
                let next = replace_text(original, find, &replacement, case_sensitive, exact);
                if next == *original {
                    continue;
                }
                ops.push(csvx_core::workbook::Op::SetCell {
                    row: start + offset as u64,
                    column: column.clone(),
                    value: next,
                });
                if ops.len() >= max {
                    truncated = true;
                    break;
                }
            }
            if truncated {
                break;
            }
        }
        if truncated {
            break;
        }
        start += window.rows.len() as u64;
    }
    if preview {
        let sample: Vec<String> = ops
            .iter()
            .take(8)
            .map(|op| match op {
                csvx_core::workbook::Op::SetCell { row, column, value } => format!(
                    r#"{{"row":{},"column":{},"after":{}}}"#,
                    row + 1,
                    json_str(column),
                    json_str(value)
                ),
                _ => String::new(),
            })
            .collect();
        return respond_json(
            stream,
            200,
            &format!(
                r#"{{"op":"replace-preview","changed":{},"scanned":{},"truncated":{},"preview":[{}]}}"#,
                ops.len(),
                scanned,
                truncated,
                sample.join(",")
            ),
        );
    }
    let sidecar = csvx_core::workbook::Journal::sidecar(&path);
    let mut written = 0usize;
    let locked = csvx_core::workbook::Journal::update_locked(&sidecar, |fresh| {
        for op in &ops {
            fresh.push(op.clone());
            written += 1;
        }
        if written > 0 {
            csvx_core::workbook::record_block(&sidecar, fresh.len(), written)?;
        }
        Ok(())
    });
    match locked {
        Ok(_) => respond_json(
            stream,
            200,
            &format!(
                r#"{{"op":"replace","changed":{},"scanned":{},"truncated":{},"undo":"one batch"}}"#,
                written, scanned, truncated
            ),
        ),
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => respond_json(
            stream,
            409,
            r#"{"error":"another writer holds the journal","parameter":"action"}"#,
        ),
        Err(error) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
        ),
    }
}

fn replace_text(
    text: &str,
    find: &str,
    replacement: &str,
    case_sensitive: bool,
    exact: bool,
) -> String {
    if exact {
        let hit = if case_sensitive {
            text == find
        } else {
            text.to_lowercase() == find.to_lowercase()
        };
        return if hit {
            replacement.to_string()
        } else {
            text.to_string()
        };
    }
    if case_sensitive {
        text.replace(find, replacement)
    } else {
        let mut out = String::with_capacity(text.len());
        let lowered = text.to_lowercase();
        let needle = find.to_lowercase();
        let mut from = 0usize;
        while let Some(offset) = lowered[from..].find(&needle) {
            let begin = from + offset;
            out.push_str(&text[from..begin]);
            out.push_str(replacement);
            from = begin + needle.len();
            if needle.is_empty() {
                break;
            }
        }
        out.push_str(&text[from..]);
        out
    }
}

fn xlsx_sheets_json(path: &std::path::Path) -> String {
    csvx_core::xlsx::xlsx_sheet_visibility(path)
        .map(|sheets| {
            sheets
                .iter()
                .map(|entry| {
                    format!(
                        r#"{{"name":{},"state":{}}}"#,
                        json_str(&entry.name),
                        json_str(&entry.state)
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default()
}

/// Sheet add/rename/delete writes a derived copy (`*.csvx-edit.xlsx`), never the
/// served original. The first mutation copies; later ones edit that copy in place.
fn xlsx_mutate(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    if !path
        .extension()
        .map(|e| e.eq_ignore_ascii_case("xlsx"))
        .unwrap_or(false)
    {
        return bad_request(
            stream,
            "sheet edits need an .xlsx file",
            "path",
            "path=book.xlsx",
        );
    }
    let action = params.get("action").map(String::as_str).unwrap_or("");
    if !matches!(action, "add" | "rename" | "delete") {
        return bad_request(
            stream,
            "action must be add, rename or delete",
            "action",
            "action=rename&sheet=old&value=new",
        );
    }
    let sheet = params.get("sheet").map(|v| v.trim()).unwrap_or("");
    if action != "add" && sheet.is_empty() {
        return bad_request(
            stream,
            "sheet is required",
            "sheet",
            "sheet=<worksheet name>",
        );
    }
    let value = params.get("value").map(|v| v.trim()).unwrap_or("");
    if action == "add" && value.is_empty() && sheet.is_empty() {
        return bad_request(
            stream,
            "a new sheet needs a name",
            "value",
            "value=<new name>",
        );
    }
    if action == "rename" && value.is_empty() {
        return bad_request(
            stream,
            "rename needs a new name",
            "value",
            "value=<new name>",
        );
    }
    let is_derived = rel.to_ascii_lowercase().ends_with(".csvx-edit.xlsx");
    let target = if is_derived {
        path.clone()
    } else {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("workbook");
        path.with_file_name(format!("{stem}.csvx-edit.xlsx"))
    };
    if !is_derived {
        if let Err(error) = std::fs::copy(&path, &target) {
            return respond_json(
                stream,
                422,
                &format!(
                    r#"{{"error":{},"parameter":"path"}}"#,
                    json_str(&format!("cannot derive a copy: {error}"))
                ),
            );
        }
    }
    let name = if action == "add" && !value.is_empty() {
        value
    } else {
        sheet
    };
    let result = match action {
        "add" => csvx_core::xlsx::xlsx_add_empty_sheet(&target, name),
        "rename" => csvx_core::xlsx::xlsx_rename_sheet(&target, sheet, value),
        _ => csvx_core::xlsx::xlsx_delete_sheet(&target, sheet),
    };
    if let Err(error) = result {
        return respond_json(
            stream,
            422,
            &format!(
                r#"{{"error":{},"parameter":"sheet"}}"#,
                json_str(&error.to_string())
            ),
        );
    }
    let target_rel = target
        .strip_prefix(root)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| target.to_string_lossy().to_string());
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"path":{},"action":{},"sheets":[{}]}}"#,
            json_str(&target_rel),
            json_str(action),
            xlsx_sheets_json(&target)
        ),
    )
}

fn xlsx_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    if !path
        .extension()
        .map(|e| e.eq_ignore_ascii_case("xlsx"))
        .unwrap_or(false)
    {
        return bad_request(
            stream,
            "xlsx preview needs an .xlsx file",
            "path",
            "path=book.xlsx (CSV files use /rows or /sheet)",
        );
    }
    let sheet = params
        .get("sheet")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let limit: u64 = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(50)
        .min(MAX_ROWS_PER_REQUEST);
    // Tabs for the workbook UI: names and visibility, read straight from the zip.
    // A corrupt workbook still previews; the tabs list just stays empty.
    let sheets_json = xlsx_sheets_json(&path);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp = std::env::temp_dir().join(format!("csvx_xlsx_preview_{stamp}.csv"));
    if let Err(e) = csvx_core::xlsx::read_xlsx_to_csv(&path, &temp, sheet.as_deref()) {
        let _ = std::fs::remove_file(&temp);
        return respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        );
    }
    let view = csvx_core::ops::ViewRequest {
        path: temp.clone(),
        delimiter: delimiter(params),
        start: 0,
        count: limit,
    }
    .execute();
    let _ = std::fs::remove_file(&temp);
    match view {
        Ok(view) => {
            let window = view.window;
            let cols: Vec<String> = window.columns.iter().map(|c| json_str(c)).collect();
            let rows: Vec<String> = window
                .rows
                .iter()
                .map(|row| {
                    let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
                    format!("[{}]", cells.join(","))
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"path":{},"sheet":{},"sheets":[{}],"columns":[{}],"rows":[{}],"total":{},"limit":{limit}}}"#,
                    json_str(&rel),
                    sheet
                        .as_deref()
                        .map(json_str)
                        .unwrap_or_else(|| "null".into()),
                    sheets_json,
                    cols.join(","),
                    rows.join(","),
                    window.total
                ),
            )
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// The encoding the reader detected for this file, in the same words `/meta` uses.
///
/// The grid shows decoded text; without this the interface cannot tell a user why a GBK
/// file opens correctly or which encoding an export will start from.
fn source_encoding_label(path: &Path) -> &'static str {
    csvx_core::encoding::detect(path)
        .map(|encoding| encoding.label())
        .unwrap_or("utf-8")
}

fn sheet_meta(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let options = csvx_core::sheet::ReadOptions {
        delimiter: delimiter(params),
    };
    let sheet = match csvx_core::sheet::Sheet::open(&path, options) {
        Ok(s) => s,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let columns = match sheet.columns() {
        Ok(c) => c,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let rows = sheet.rows().unwrap_or(0);
    let cols: Vec<String> = columns.iter().map(|c| json_str(c)).collect();
    let caps: Vec<String> = sheet.capabilities().iter().map(|c| json_str(c)).collect();
    let last_op: String = match sheet.ops().last() {
        Some(op) => format!(
            r#"{{"tag":{},"description":{}}}"#,
            json_str(op.tag()),
            json_str(&op.describe())
        ),
        None => "null".to_string(),
    };
    // Chrome travels with the data: a client should not need a second request to
    // learn a column's width or how its numbers print.
    let layout_json = match csvx_core::layout::Layout::load(&path) {
        Ok(layout) => {
            let resolved = layout.resolve(&columns);
            let items: Vec<String> = resolved
                .iter()
                .zip(&columns)
                .map(|(meta, original)| meta.to_json(original))
                .collect();
            format!("[{}]", items.join(","))
        }
        Err(_) => "[]".to_string(),
    };
    let frozen_count = csvx_core::layout::Layout::load(&path)
        .map(|l| l.frozen_prefix(&columns))
        .unwrap_or(0);
    let frozen_names: Vec<String> = columns
        .iter()
        .take(frozen_count)
        .map(|c| json_str(c))
        .collect();
    // Whether random access is already paid for. A client that pages a big file can
    // look here first and pre-warm instead of eating the scan inside a request.
    // **这条编辑记录还认这张表吗？** 没有底稿指纹时只有一个便宜的旁证：journal 的 mtime 比底稿还旧，
    // 说明这份 journal 是在**当前这份内容之前**写的——它很可能是别的表的编辑（12-16 实测的 ④：
    // 界面读出 X1,999，而磁盘是 X1,7）。阈值取 2 秒，避免「同一秒内先写底稿再写 journal」的抖动。
    // 提示里要带上**判断依据**：几条编辑、journal 何时改、底稿何时改。只有「可能不属于它」时，
    // 用户两个按钮都不敢按；有了具体时间他才敢决定（12-16 PM 要求）。
    let (journal_mtime, base_mtime) = {
        let sidecar = csvx_core::workbook::Journal::sidecar(&path);
        let at = |meta: io::Result<std::fs::Metadata>| -> u64 {
            meta.ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0)
        };
        (
            at(std::fs::metadata(&sidecar)),
            at(std::fs::metadata(&path)),
        )
    };
    let journal_stale = journal_is_stale(&path);
    // 底稿的廉价指纹（大小 + mtime）：焦点探针用它看「Excel 另存/同步工具重写」。
    // 它**不进** journal 的 `stamp`，所以不改变 `/edit` 的 compare-and-set 语义。
    let source_stamp = std::fs::metadata(&path)
        .map(|m| format!("{}:{}", m.len(), base_mtime))
        .unwrap_or_default();
    let index_sidecar = csvx_core::index::SparseIndex::sidecar_path(&path);
    let indexed = index_sidecar.exists();
    let index_bytes = if indexed {
        std::fs::metadata(&index_sidecar)
            .map(|m| m.len())
            .unwrap_or(0)
    } else {
        0
    };
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"path":{},"stamp":{},"sourceStamp":{},"columns":[{}],"frozenColumns":[{}],"rows":{},"encoding":{},"delimiter":{},"edited":{},"operations":{},"lastOperation":{},"capabilities":[{}],"layout":{},"journal":{},"journalStale":{},"journalMtime":{},"baseMtime":{},"indexed":{},"indexBytes":{},"parquet":{{"fresh":{},"bytes":{}}},"cost":{}}}"#,
            json_str(&params.get("path").cloned().unwrap_or_default()),
            json_str(&journal_stamp(&path)),
            json_str(&source_stamp),
            cols.join(","),
            frozen_names.join(","),
            rows,
            json_str(source_encoding_label(&path)),
            json_str(&(delimiter(params).byte() as char).to_string()),
            !sheet.is_pristine(),
            sheet.op_count(),
            last_op,
            caps.join(","),
            layout_json,
            json_str(&sheet.journal_path().to_string_lossy()),
            journal_stale,
            journal_mtime,
            base_mtime,
            indexed,
            index_bytes,
            csvx_core::sql_cache::is_fresh(&path),
            std::fs::metadata(csvx_core::sql_cache::sidecar(&path))
                .map(|m| m.len())
                .unwrap_or(0),
            {
                // Published costs, not measured ones: these are the tiers the docs
                // promise, so a client can decide before it asks for a page.
                let warm = csvx_core::sql_cache::is_fresh(&path);
                let tier = if warm { "warm" } else { "cold" };
                let filter_ms = if warm { 260 } else { 1000 };
                let order_ms = if warm { 340 } else { 1400 };
                let hint = if warm {
                    "the columnar cache is present: filtered and ordered pages are on the fast tier"
                } else {
                    "POST /parquet builds the columnar cache (about 11 s for 2.5 GB) and moves this sheet to the fast tier"
                };
                format!(
                    r#"{{"tier":{},"filterFirstPageMs":{filter_ms},"orderFirstPageMs":{order_ms},"hint":{}}}"#,
                    json_str(tier),
                    json_str(hint)
                )
            }
        ),
    )
}

/// `GET /rows?keys=b:12,v:3` — resolve stable row keys to their current rows.
///
/// The order is the order asked for. A key that no longer exists is reported in
/// `missing`, not silently dropped, so a front-end can clear its selection.
fn rows_by_keys_endpoint(
    stream: &mut TcpStream,
    path: &Path,
    params: &HashMap<String, String>,
    keys: &str,
) -> io::Result<()> {
    const MAX_KEYS: usize = 200;
    let mut wanted: Vec<csvx_core::workbook::RowId> = Vec::new();
    let mut malformed: Vec<String> = Vec::new();
    for raw in keys.split(',').map(str::trim).filter(|k| !k.is_empty()) {
        match raw.split_once(':') {
            Some(("b", n)) => match n.parse::<u64>() {
                Ok(index) => wanted.push(csvx_core::workbook::RowId::Base(index)),
                Err(_) => malformed.push(raw.to_string()),
            },
            Some(("v", n)) => match n.parse::<u64>() {
                Ok(id) => wanted.push(csvx_core::workbook::RowId::Virtual(id)),
                Err(_) => malformed.push(raw.to_string()),
            },
            _ => malformed.push(raw.to_string()),
        }
    }
    if !malformed.is_empty() {
        return bad_request(
            stream,
            &format!("unreadable key(s): {}", malformed.join(", ")),
            "keys",
            "keys=b:12,b:13 or keys=v:3",
        );
    }
    if wanted.len() > MAX_KEYS {
        return bad_request(
            stream,
            &format!("at most {MAX_KEYS} keys per request"),
            "keys",
            "ask for a smaller selection",
        );
    }
    let sidecar = Journal::sidecar(path);
    let journal = match Journal::load(&sidecar) {
        Ok(journal) => journal,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let resolved = match workbook::rows_by_keys(path, journal.ops(), delimiter(params), &wanted) {
        Ok(rows) => rows,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let columns: Vec<String> = match workbook::column_layout(
        journal.ops(),
        &workbook::base_header(path, delimiter(params))?,
    ) {
        Ok(layout) => layout.into_iter().map(|(name, _)| name).collect(),
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let found_keys: Vec<String> = resolved
        .iter()
        .map(|(_, key, _)| match key {
            csvx_core::workbook::RowId::Base(i) => format!("b:{i}"),
            csvx_core::workbook::RowId::Virtual(i) => format!("v:{i}"),
        })
        .collect();
    let row_numbers: Vec<String> = resolved
        .iter()
        .map(|(logical, _, _)| (logical + 1).to_string())
        .collect();
    let missing: Vec<String> = wanted
        .iter()
        .filter(|key| !resolved.iter().any(|(_, found, _)| *found == **key))
        .map(|key| match key {
            csvx_core::workbook::RowId::Base(i) => format!("b:{i}"),
            csvx_core::workbook::RowId::Virtual(i) => format!("v:{i}"),
        })
        .collect();
    // The same projection and horizontal slice every other window offers.
    let cells: Vec<Vec<String>> = resolved.iter().map(|(_, _, cells)| cells.clone()).collect();
    let projected = match requested_columns(params) {
        None => (columns, cells),
        Some(wanted) => match project_window(&columns, &cells, &wanted) {
            Ok(pair) => pair,
            Err(e) => return bad_request(stream, &e, "columns", "columns=a,b,c"),
        },
    };
    let (display_columns, display_rows) = slice_columns(projected.0, projected.1, params);
    let rows_json: Vec<String> = display_rows
        .iter()
        .map(|cells| {
            let items: Vec<String> = cells.iter().map(|c| json_str(c)).collect();
            format!("[{}]", items.join(","))
        })
        .collect();
    let cols_json: Vec<String> = display_columns.iter().map(|c| json_str(c)).collect();
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"columns":[{}],"rowKeys":[{}],"rowNumbers":[{}],"rows":[{}],"missing":[{}]}}"#,
            cols_json.join(","),
            found_keys
                .iter()
                .map(|k| json_str(k))
                .collect::<Vec<_>>()
                .join(","),
            row_numbers.join(","),
            rows_json.join(","),
            missing
                .iter()
                .map(|k| json_str(k))
                .collect::<Vec<_>>()
                .join(",")
        ),
    )
}

fn rows(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
    cache: &ResultCache,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(start) = number_param(stream, params, "start", 0)? else {
        return Ok(());
    };
    let Some(count) = number_param(stream, params, "count", 100)? else {
        return Ok(());
    };
    let requested = count;
    let count = count.min(MAX_ROWS_PER_REQUEST);

    // `keys=` answers "where did my selection go?" — the inverse of `rowKeys`. A client
    // that kept `b:12` through an insert asks for it and gets the row number back.
    if let Some(keys) = params.get("keys") {
        return rows_by_keys_endpoint(stream, &path, params, keys);
    }

    // A filter without an order has no need to materialise the whole result: SQL
    // LIMIT/OFFSET lets the engine stop as soon as it has the page (plus one, to know
    // whether there is another). On a 2.5 GB file this is the difference between a
    // 15-second first page and a two-second one for a selective filter.
    if !csvx_core::sheet::has_edits(&path)
        && (params.contains_key("where")
            || params.contains_key("whereAny")
            || params.contains_key("order"))
    {
        let filter = filter_clause(params);
        let mut where_sql = String::new();
        if let Some(clause) = filter.as_ref() {
            where_sql = format!(" WHERE {clause}");
        }
        let order_sql = match params.get("order") {
            None => String::new(),
            Some(raw) => match order_clause(
                raw,
                params
                    .get("desc")
                    .map(|v| v == "1" || v == "true")
                    .unwrap_or(false),
            )
            .and_then(|(clause, used)| match known_columns(&path, params) {
                Ok(known) => {
                    if let Some(missing) = used.iter().find(|c| !known.contains(c)) {
                        return Err(format!(
                            "cannot order by '{missing}': available columns: {}",
                            known.join(", ")
                        ));
                    }
                    Ok(clause)
                }
                Err(e) => Err(e.to_string()),
            }) {
                Ok(clause) => format!(" {clause}"),
                Err(e) => return bad_request(stream, &e, "order", "order=col[:asc|desc]"),
            },
        };
        if filter.is_some() || !order_sql.is_empty() {
            // LIMIT/OFFSET goes to the engine, so a first page costs the rows it shows
            // (plus one). Without it an ordered first page sorted 684 917 wide rows and
            // collected 200 000 of them before answering: 15.5 seconds for ten rows.
            let statement = format!(
                "SELECT * FROM t{where_sql}{order_sql} LIMIT {} OFFSET {start}",
                count.saturating_add(1)
            );
            let parameter = if filter.is_none() { "order" } else { "where" };
            return respond_filtered_page(
                stream,
                &path,
                params,
                &statement,
                Page {
                    start,
                    count,
                    requested,
                },
                parameter,
            );
        }
    }

    // `where` / `order` turn a raw scan into a filtered, ordered view. They are
    // synonyms for the SQL endpoint, so the two cannot drift apart.
    //
    // A file with a journal makes this harder: SQL reads the base bytes, so it
    // would answer with pre-edit values. The edited sheet is materialised to a temp
    // file first (and refused above a size ceiling rather than quietly filling the
    // disk), so filtering and sorting agree with what /rows shows.
    if (params.contains_key("where")
        || params.contains_key("whereAny")
        || params.contains_key("order"))
        && csvx_core::sheet::has_edits(&path)
    {
        let options = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        let fingerprint = Stamp::journal(&path);
        let key = path.to_string_lossy().to_string();
        {
            let mut guard = material_cache()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let stale = match guard.get(&key) {
                Some((stamp, _)) => *stamp != fingerprint,
                None => true,
            };
            if stale {
                // Dropping the old entry removes its temp file.
                guard.remove(&key);
                let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
                drop(rx);
                match csvx_core::sheet::materialize(&path, &options, &tx) {
                    Ok(materialised) => {
                        guard.insert(key.clone(), (fingerprint, materialised));
                    }
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                }
            }
        }

        let mut query = String::from("SELECT * FROM t");
        if let Some(clause) = filter_clause(params) {
            query.push_str(" WHERE ");
            query.push_str(&clause);
        }
        if let Some(order) = params.get("order").filter(|o| !o.is_empty()) {
            let default_desc = params
                .get("desc")
                .map(|v| v == "1" || v == "true")
                .unwrap_or(false);
            match order_clause(order, default_desc) {
                Ok((clause, used)) => match known_columns(&path, params) {
                    Ok(known) => {
                        if let Some(missing) = used.iter().find(|c| !known.contains(c)) {
                            return bad_request(
                                stream,
                                &format!(
                                    "cannot order by '{missing}': {}",
                                    csvx_core::csv_reader::column_candidates(missing, &known)
                                ),
                                "order",
                                "order=<one of the columns in /columns>",
                            );
                        }
                        query.push_str(&clause);
                    }
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                },
                Err(e) => {
                    return bad_request(
                        stream,
                        &e,
                        "order",
                        "order=amount or order=amount:desc,id:asc",
                    )
                }
            }
        }
        let guard = material_cache()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let path_buf = guard
            .get(&key)
            .map(|(_, m)| m.path().to_path_buf())
            .unwrap_or_else(|| path.clone());
        drop(guard);
        let statement = query;
        return respond_rows_from_cache(
            stream,
            cache,
            RowWindow {
                path: &path_buf,
                source: &path_buf,
                statement: &statement,
                start,
                count,
                requested,
            },
            params,
        );
    }
    if params.contains_key("where")
        || params.contains_key("whereAny")
        || params.contains_key("order")
    {
        let mut query = String::from("SELECT * FROM t");
        if let Some(clause) = filter_clause(params) {
            query.push_str(" WHERE ");
            query.push_str(&clause);
        }
        if let Some(order) = params.get("order").filter(|o| !o.is_empty()) {
            let default_desc = params
                .get("desc")
                .map(|v| v == "1" || v == "true")
                .unwrap_or(false);
            match order_clause(order, default_desc) {
                Ok((clause, used)) => match known_columns(&path, params) {
                    Ok(known) => {
                        if let Some(missing) = used.iter().find(|c| !known.contains(c)) {
                            return bad_request(
                                stream,
                                &format!(
                                    "cannot order by '{missing}': {}",
                                    csvx_core::csv_reader::column_candidates(missing, &known)
                                ),
                                "order",
                                "order=<one of the columns in /columns>",
                            );
                        }
                        query.push_str(&clause);
                    }
                    Err(e) => {
                        return respond_json(
                            stream,
                            422,
                            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                        )
                    }
                },
                Err(e) => {
                    return bad_request(
                        stream,
                        &e,
                        "order",
                        "order=amount or order=amount:desc,id:asc",
                    )
                }
            }
        }
        return respond_rows_from_cache(
            stream,
            cache,
            RowWindow {
                path: &path,
                source: &path,
                statement: &query,
                start,
                count,
                requested,
            },
            params,
        );
    }

    // A file with a journal is a sheet: the window must show the edits, not the
    // raw bytes. This is the same code path the CLI uses, so the two cannot
    // disagree about what a row means.
    if csvx_core::sheet::has_edits(&path) {
        return respond_sheet_window(stream, &path, start, count, requested, params);
    }

    // With `sql=`, the window is taken from the query result instead of the
    // raw file: a table can page a filtered/sorted view directly. The result is
    // materialised once (up to a cap) and later pages are slices, so scrolling
    // does not re-scan a 10 GB file per frame.
    if let Some(statement) = params.get("sql") {
        return respond_rows_from_cache(
            stream,
            cache,
            RowWindow {
                path: &path,
                source: &path,
                statement,
                start,
                count,
                requested,
            },
            params,
        );
    }

    // The simple no-edit window is the typed ViewRequest, so HTTP and CLI share the
    // same row-numbering and window semantics instead of two viewer call sites.
    let view = match (ViewRequest {
        path: path.clone(),
        delimiter: delimiter(params),
        start,
        count,
    })
    .execute()
    {
        Ok(view) => view.window,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let total = view.total;
    let headers = view.columns;
    let windowed = view.rows;
    let projected = match requested_columns(params) {
        None => (headers.clone(), windowed),
        Some(wanted) => match project_window(&headers, &windowed, &wanted) {
            Ok(pair) => pair,
            Err(e) => return bad_request(stream, &e, "columns", "columns=a,b,c"),
        },
    };
    let (display_columns, display_rows) = slice_columns(projected.0, projected.1, params);
    let base_keys: Vec<csvx_core::workbook::RowId> = (0..display_rows.len())
        .map(|i| csvx_core::workbook::RowId::Base(start + i as u64))
        .collect();
    let row_keys = row_keys_json(&base_keys);
    let rows: Vec<String> = display_rows
        .iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
            format!("[{}]", cells.join(","))
        })
        .collect();

    // Column names travel with every window: a client that only pages rows
    // would otherwise have to make a second request to render a header.
    let headers = display_columns.clone();
    let cols: Vec<String> = headers.iter().map(|c| json_str(c)).collect();
    let frozen: Vec<String> = csvx_core::layout::Layout::load(&path)
        .map(|l| {
            let count = l.frozen_prefix(&headers);
            headers.iter().take(count).map(|c| json_str(c)).collect()
        })
        .unwrap_or_default();
    if params.get("format").map(String::as_str) == Some("csv") {
        return respond_window_as_csv(stream, &display_columns, &display_rows);
    }
    // total comes from the typed window above.
    // Every page answers these, whether it was filtered or not: a client that has to
    // branch on the shape of a response is a client that will get it wrong.
    let past_end = total > 0 && start >= start.saturating_add(rows.len() as u64);
    let body = format!(
        r#"{{"start":{start},"count":{},"requested":{requested},"limit":{MAX_ROWS_PER_REQUEST},"total":{total},"totalExact":true,"hasMore":{},"pastEnd":{past_end},"columns":[{}],"frozenColumns":[{}],"rows":[{}],"rowKeys":{},"edited":false,"operations":0}}"#,
        rows.len(),
        (start + rows.len() as u64) < total,
        cols.join(","),
        frozen.join(","),
        rows.join(","),
        row_keys
    );
    respond_json(stream, 200, &body)
}

/// Exact AND count for a `where` with several `|`-joined clauses. Rows are not
/// returned: callers page the filtered result through `/rows`, which already
/// applies the same AND semantics.
fn filter_count_joined(
    stream: &mut TcpStream,
    path: &Path,
    expr: &str,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let mut predicates = Vec::new();
    for part in expr
        .split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let spec = match FilterSpec::parse(part) {
            Ok(spec) => spec,
            Err(error) => {
                return respond_json(
                    stream,
                    400,
                    &format!(r#"{{"error":{},"parameter":"where"}}"#, json_str(&error)),
                )
            }
        };
        match sql_predicate(&spec) {
            Some(predicate) => predicates.push(predicate),
            None => {
                return respond_json(
                    stream,
                    400,
                    &format!(
                        r#"{{"error":{},"parameter":"where"}}"#,
                        json_str(&format!("cannot express '{}' as a joined clause", part))
                    ),
                )
            }
        }
    }
    if predicates.is_empty() {
        return bad_request(
            stream,
            "where has no clauses",
            "where",
            "pass where=city=CDMX",
        );
    }
    let statement = format!(
        "SELECT COUNT(*) FROM t WHERE ({})",
        predicates.join(" AND ")
    );
    match sql::query_with_timeout(path, &statement, 1, delimiter(params), query_timeout_ms()) {
        Ok(result) => {
            let matched: usize = result
                .rows
                .first()
                .and_then(|row| row.first())
                .and_then(|cell| cell.trim().parse().ok())
                .unwrap_or(0);
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"scanned":{matched},"matched":{matched},"truncated":false,"source":"sql","rows":[],"next":null,"partial":false}}"#
                ),
            )
        }
        Err(error) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&error.to_string())),
        ),
    }
}

fn query(stream: &mut TcpStream, root: &Path, params: &HashMap<String, String>) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(statement) = params.get("sql") else {
        return bad_request(
            stream,
            "没有给 sql 参数",
            "sql",
            "sql 给一条 SELECT 语句，例如 sql=SELECT count(*) FROM t",
        );
    };
    const QUERY_LIMIT: usize = 10_000;
    let asked: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(sql::DEFAULT_LIMIT);
    // Truncation that hides itself is how a client ends up believing it saw every row.
    let limit = asked.min(QUERY_LIMIT);
    match sql::query_with_timeout(
        &path,
        statement,
        limit,
        delimiter(params),
        query_timeout_ms(),
    ) {
        Ok(result) => {
            let cols: Vec<String> = result.columns.iter().map(|c| json_str(c)).collect();
            let requested_limit = asked;
            let rows: Vec<String> = result
                .rows
                .iter()
                .map(|row| {
                    let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
                    format!("[{}]", cells.join(","))
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"columns":[{}],"rows":[{}],"truncated":{},"limit":{limit},"requestedLimit":{requested_limit}}}"#,
                    cols.join(","),
                    rows.join(","),
                    result.truncated
                ),
            )
        }
        // A timeout is neither the caller's mistake nor a broken file: 504 says the
        // engine was stopped, and the hint names the knob that produced it.
        Err(e) if e.kind() == io::ErrorKind::TimedOut => respond_json(
            stream,
            504,
            &format!(
                r#"{{"error":{},"parameter":"sql","hint":{}}}"#,
                json_str(TIMEOUT_ERROR),
                json_str(TIMEOUT_HINT)
            ),
        ),
        // An SQL mistake is the caller's mistake: say so with the same three-field
        // shape every other 400 uses, and keep the engine's own wording in `detail` —
        // DuckDB's message is the useful part, but it is not a whole response.
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":"the query could not be run","parameter":"sql","hint":{},"detail":{}}}"#,
                json_str("pass a SELECT statement over the file, e.g. sql=SELECT count(*) FROM t"),
                json_str(&io_error_text(&e))
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Stream a file under the root as a download.
///
/// Deliberately no range support and no content sniffing beyond the extension:
/// a local single-user tool needs "give me the bytes", not a CDN.
fn download(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let name = rel.rsplit('/').next().unwrap_or("download");
    let disposition = content_disposition(name);
    // Stream, do not `std::fs::read`: a CSV export can be gigabytes, and reading it whole
    // puts the entire file in RAM for one request. The comment above always said stream.
    respond_file(stream, &path, "application/octet-stream", &disposition)
}

/// Copy a file to the client in bounded chunks instead of buffering it.
/// A byte-for-byte copy that stops early: `limit` asks for the first N data rows, and
/// routing that through SQL would let the engine retype the numbers. The header line is
/// always kept, and a file whose last line has no newline is still terminated.
/// A byte-for-byte copy of the first `start + limit` rows, header included.
///
/// A paged export used to fall through to SQL, which retypes the columns (`11.50` →
/// `11.5`): the first volume was a copy and the second was not. Volumes must be pieces of
/// the same file, so the window is taken from the bytes on disk.
fn respond_window_lines(
    stream: &mut TcpStream,
    path: &Path,
    start: usize,
    limit: usize,
    header: bool,
) -> io::Result<()> {
    use std::io::{BufReader, Write};

    let file = std::fs::File::open(path)?;
    let mut reader = BufReader::with_capacity(1 << 20, file);
    let mut body: Vec<u8> = Vec::new();
    let mut record = Vec::new();
    // The header is one record, not one line: a quoted newline in the header would
    // otherwise split it across two volumes.
    if header {
        let read = csvx_core::csv_reader::read_record(&mut reader, &mut record)?;
        if read > 0 {
            body.extend_from_slice(&record);
            if body.last().copied() != Some(b'\n') {
                body.push(b'\n');
            }
        }
    }
    let mut skipped = 0usize;
    while skipped < start {
        if csvx_core::csv_reader::read_record(&mut reader, &mut record)? == 0 {
            break;
        }
        skipped += 1;
    }
    let mut taken = 0usize;
    while taken < limit {
        if csvx_core::csv_reader::read_record(&mut reader, &mut record)? == 0 {
            break;
        }
        body.extend_from_slice(&record);
        if body.last().copied() != Some(b'\n') {
            body.push(b'\n');
        }
        taken += 1;
    }
    write!(stream, "HTTP/1.1 200 OK\r\n")?;
    write!(stream, "Content-Type: text/csv; charset=utf-8\r\n")?;
    write!(stream, "Content-Length: {}\r\n", body.len())?;
    write!(
        stream,
        "Content-Disposition: {}\r\n",
        content_disposition(&file_name_of(path))
    )?;
    // The frontend lives on another port: without these headers the browser refuses the
    // response, the export never completes, and the UI shows nothing at all. This path was
    // the one response that forgot them, which only showed up once plain copies started
    // taking it (the notice E2E timed out waiting for an export status).
    write!(stream, "{}", cors_headers())?;
    write!(stream, "Connection: close\r\n\r\n")?;
    stream.write_all(&body)?;
    stream.flush()
}

/// A `Content-Disposition` that survives non-ASCII file names.
///
/// `filename="…"` is Latin-1 in practice, so a Chinese name gets mangled by anything that
/// honours the plain form. RFC 5987's `filename*=UTF-8''…` carries the real name; both are
/// sent, the plain one as an ASCII fallback for old clients.
fn content_disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| if c.is_ascii() && c != '"' { c } else { '_' })
        .collect();
    if ascii == name {
        return format!("attachment; filename=\"{ascii}\"");
    }
    let mut encoded = String::new();
    for byte in name.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

fn respond_file(
    stream: &mut TcpStream,
    path: &Path,
    content_type: &str,
    disposition: &str,
) -> io::Result<()> {
    use std::io::Read;

    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let request = http_ctx::current();
    let elapsed_ms = request.started.elapsed().as_secs_f64() * 1000.0;

    // A single range, so `curl -C -` can resume a large export. An out-of-bounds range is
    // answered 416 with the real length, which is how the client learns where to restart.
    let (status, start, length, content_range) = match request.range {
        Some((first, last)) if first < len => {
            let last = last.unwrap_or(len - 1).min(len - 1);
            if last < first {
                return respond_json(
                    stream,
                    416,
                    &format!(
                        r#"{{"error":"the byte range is empty","parameter":"Range","hint":{}}}"#,
                        json_str(&format!("the file is {len} bytes; ask for bytes=0-"))
                    ),
                );
            }
            (
                206,
                first,
                last - first + 1,
                Some(format!("bytes {}-{}/{}", first, last, len)),
            )
        }
        Some(_) => {
            return respond_json(
                stream,
                416,
                &format!(
                    r#"{{"error":"the byte range does not fit the file","parameter":"Range","hint":{}}}"#,
                    json_str(&format!("the file is {len} bytes; ask for bytes=0-"))
                ),
            );
        }
        None => (200, 0, len, None),
    };
    metrics::shared().record(&request.route, status, elapsed_ms);
    let range_header = content_range
        .map(|value| format!("Content-Range: {value}\r\n"))
        .unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {status} {}\r\n\
         X-Response-Time: {elapsed_ms:.1}ms\r\n\
         Content-Type: {content_type}\r\n\
         Content-Disposition: {disposition}\r\n\
         Accept-Ranges: bytes\r\n\
         {range_header}\
         Content-Length: {length}\r\n\
         {}Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        reason_for(status),
        cors_headers()
    );
    stream.write_all(head.as_bytes())?;
    if request.head_only {
        return stream.flush();
    }
    if start > 0 {
        use std::io::Seek;
        file.seek(std::io::SeekFrom::Start(start))?;
    }
    let mut reader = std::io::BufReader::with_capacity(1024 * 1024, file);
    let mut buf = vec![0u8; 1024 * 1024];
    let mut remaining = length;
    while remaining > 0 {
        let want = (buf.len() as u64).min(remaining) as usize;
        let n = reader.read(&mut buf[..want])?;
        if n == 0 {
            break;
        }
        stream.write_all(&buf[..n])?;
        remaining -= n as u64;
    }
    stream.flush()
}

/// Run a query and return its rows as CSV text (not JSON) so it can be piped
/// straight into another tool.
/// Build a WHERE clause from `where` (AND) / `whereAny` (OR), `|`-separated.
///
/// Predicates are parsed with the same grammar as the CLI filter
/// (`col=value`, `col~text`, `col>number`, `col empty`) and then rendered as
/// SQL, which keeps string values quoted instead of letting them be read as
/// column names — and keeps a value can never break out of its literal.
fn filter_clause(params: &HashMap<String, String>) -> Option<String> {
    let render = |raw: &str, op: &str| -> Option<String> {
        let parts: Vec<String> = raw
            .split('|')
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .filter_map(|p| FilterSpec::parse(p).ok())
            .filter_map(|spec| sql_predicate(&spec))
            .collect();
        if parts.is_empty() {
            None
        } else {
            Some(format!("({})", parts.join(&format!(" {op} "))))
        }
    };
    params
        .get("where")
        .and_then(|raw| render(raw, "AND"))
        .or_else(|| params.get("whereAny").and_then(|raw| render(raw, "OR")))
}

fn sql_predicate(spec: &FilterSpec) -> Option<String> {
    let column = &spec.column;
    let quote = |v: &str| format!("'{}'", v.replace('\'', "''"));
    let numeric = spec.value.trim().parse::<f64>().is_ok();
    let value = if numeric {
        spec.value.trim().to_string()
    } else {
        quote(&spec.value)
    };
    let sql = match spec.op {
        filter::Op::Eq => format!("{column} = {}", quote(&spec.value)),
        filter::Op::Ne => format!("{column} <> {}", quote(&spec.value)),
        filter::Op::Contains => format!(
            "{column} LIKE {}",
            quote(&format!("%{}%", spec.value.replace('%', "\\%")))
        ),
        filter::Op::Gt => format!("{column} > {value}"),
        filter::Op::Gte => format!("{column} >= {value}"),
        filter::Op::Lt => format!("{column} < {value}"),
        filter::Op::Lte => format!("{column} <= {value}"),
        filter::Op::Empty => format!("({column} IS NULL OR {column} = '')"),
        filter::Op::NotEmpty => format!("({column} IS NOT NULL AND {column} <> '')"),
        // `in a,b,c` becomes a quoted SQL list.
        filter::Op::In => {
            let list: Vec<String> = spec.value.split(',').map(|v| quote(v.trim())).collect();
            format!("{column} IN ({})", list.join(", "))
        }
        // DuckDB's regexp_match is RE2-like; the CLI validated the pattern.
        filter::Op::Regex => format!("regexp_matches({column}, {})", quote(&spec.value)),
        // Wildcards stay on the native matcher: LIKE's case rules would differ.
        filter::Op::Wildcard => return None,
    };
    Some(sql)
}

/// `format=csv` (the default) but not xlsx/json/ndjson.
fn format_is_csv(params: &HashMap<String, String>) -> bool {
    match params.get("format") {
        None => true,
        Some(value) => value.trim().eq_ignore_ascii_case("csv") || value.trim().is_empty(),
    }
}

/// A download name derived from the sheet: `orders.csv` exported as xlsx downloads as
/// `orders.xlsx`, as GBK CSV as `orders-gbk.csv`.
///
/// Every result used to be called `result.xlsx` / `result.csv`. In a Downloads folder that
/// is unusable: ten exports become `result.csv`, `result (1).csv`, … with nothing saying
/// which table each one came from.
fn export_file_name(path: &Path, format: &str, encoding: Option<&str>) -> String {
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "export".to_string());
    let suffix = match format {
        "xlsx" => "xlsx".to_string(),
        "tsv" => "tsv".to_string(),
        "json" => "json".to_string(),
        "ndjson" => "ndjson".to_string(),
        _ => match encoding.map(str::to_ascii_lowercase).as_deref() {
            // `orders-gbk.csv` rather than `orders.gbk.csv`: the encoding is part of the
            // name a person reads, not another extension.
            Some(other) if !other.is_empty() && other != "utf-8" => format!("-{other}.csv"),
            _ => ".csv".to_string(),
        },
    };
    if suffix.starts_with('-') {
        format!("{stem}{suffix}").replace('"', "'")
    } else {
        format!("{stem}.{suffix}").replace('"', "'")
    }
}

/// The encoding an export asks for, in a form `export_file_name` can use.
fn export_name_encoding(params: &HashMap<String, String>) -> Option<&str> {
    params.get("encoding").map(String::as_str)
}

/// `Content-Disposition` for an export, named after the sheet.
fn export_disposition(path: &Path, format: &str, encoding: Option<&str>) -> String {
    content_disposition(&export_file_name(path, format, encoding))
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "export.csv".to_string())
}

/// The encoding an export asks for; UTF-8 when nothing was asked.
fn export_encoding(params: &HashMap<String, String>) -> csvx_core::encoding::TextEncoding {
    match params
        .get("encoding")
        .map(|v| v.trim().to_ascii_lowercase())
    {
        Some(name) if !name.is_empty() && name != "utf-8" && name != "utf8" => {
            csvx_core::encoding::parse_name(&name)
                .unwrap_or(csvx_core::encoding::TextEncoding::Utf8 { bom: false })
        }
        _ => csvx_core::encoding::TextEncoding::Utf8 { bom: false },
    }
}

fn export_encoding_label(params: &HashMap<String, String>) -> &'static str {
    export_encoding(params).label()
}

/// GBK can lose characters that have no mapping; a partial answer is worse than a
/// clear one, so an unmappable row fails the export instead of being replaced by '?'.
/// The first cell the target encoding cannot represent, as (1-based data row, column).
/// Reported instead of shipping a file where the user's data became '?'.
fn export_unmappable(
    columns: &[String],
    rows: &[Vec<String>],
    params: &HashMap<String, String>,
) -> Option<(usize, String)> {
    let encoding = export_encoding(params);
    if matches!(encoding, csvx_core::encoding::TextEncoding::Utf8 { .. }) {
        return None;
    }
    for (index, row) in rows.iter().enumerate() {
        for (position, cell) in row.iter().enumerate() {
            let (_, _, unmappable) = encoding.encoding().encode(cell);
            if unmappable {
                let column = columns
                    .get(position)
                    .cloned()
                    .unwrap_or_else(|| format!("第 {} 列", position + 1));
                return Some((index + 1, column));
            }
        }
    }
    None
}

/// A UTF-8 scratch copy of a non-UTF-8 source, removed when the handler returns.
///
/// The engine reads CSV as UTF-8 only, so a GBK file could be shown in the grid (the
/// reader decodes) but not exported (`This file is not utf-8 encoded`). Transcoding once
/// up front makes "I can see it" and "I can export it" the same statement.
struct ScratchCopy {
    dir: std::path::PathBuf,
}

impl ScratchCopy {
    fn new() -> Self {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "csvx-export-{}-{stamp}-{}",
            std::process::id(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    /// Copy `source` into the scratch directory as UTF-8 and return the new path.
    fn write_utf8(&self, source: &Path) -> io::Result<std::path::PathBuf> {
        use std::io::Write;
        let target = self.dir.join("decoded.csv");
        let mut reader = csvx_core::encoding::open_decoded(source)?;
        let mut out = std::io::BufWriter::new(std::fs::File::create(&target)?);
        std::io::copy(&mut reader, &mut out)?;
        out.flush()?;
        Ok(target)
    }
}

impl Drop for ScratchCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn encode_export(text: &str, params: &HashMap<String, String>) -> Vec<u8> {
    let encoding = export_encoding(params);
    match encoding {
        csvx_core::encoding::TextEncoding::Utf8 { bom: false } => text.as_bytes().to_vec(),
        other => {
            let mut bytes = Vec::with_capacity(text.len());
            if matches!(other, csvx_core::encoding::TextEncoding::Utf8 { bom: true }) {
                bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            let (encoded, _, unmappable) = other.encoding().encode(text);
            if unmappable {
                // `encode` replaces what it cannot map; report it rather than shipping
                // a file with '?' where the user's data used to be.
                return Vec::new();
            }
            bytes.extend_from_slice(&encoded);
            bytes
        }
    }
}

/// Volumes of a plain CSV as one zip: `/export?archive=zip`.
///
/// Each entry holds exactly the bytes `/export?limit=&start=` copies for the same
/// window, header included, but one pass over the sheet produces all of them: fifty
/// volumes cost one read instead of fifty. The archive goes to a scratch file and is
/// streamed back, so a GB sheet never sits in RAM (at most one volume does).
///
/// `parts` is a ceiling, not a target: asking for fewer volumes than the sheet needs
/// is refused, because a zip that silently stops at volume 3 looks complete.
fn export_zip(
    stream: &mut TcpStream,
    path: &Path,
    source: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    for (key, hint) in [
        ("sql", "sql=SELECT..."),
        ("where", "where=col=value"),
        ("whereAny", "whereAny=..."),
        ("order", "order=col[:asc|desc]"),
        ("columns", "columns=a,b"),
    ] {
        if params.contains_key(key) {
            return bad_request(
                stream,
                "archive=zip only packages a plain copy of the sheet; drop this parameter, or download the volumes one at a time",
                key,
                hint,
            );
        }
    }
    if !format_is_csv(params) {
        return bad_request(
            stream,
            "archive=zip writes CSV volumes; ask for one volume per request for xlsx/tsv/json",
            "format",
            "format=csv",
        );
    }
    let wants_encoding = params
        .get("encoding")
        .map(|value| {
            !value.trim().is_empty()
                && !value.eq_ignore_ascii_case("utf-8")
                && !value.eq_ignore_ascii_case("utf8")
        })
        .unwrap_or(false);
    if wants_encoding {
        return bad_request(
            stream,
            "archive=zip holds the UTF-8 bytes of the sheet; convert the volumes one at a time to transcode",
            "encoding",
            "encoding=utf-8",
        );
    }
    let limit = params
        .get("limit")
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|rows| *rows > 0)
        .unwrap_or(100_000)
        .min(MAX_VOLUME_ROWS);
    let parts: Option<usize> = match params.get("parts") {
        None => None,
        Some(raw) => match raw.parse::<usize>() {
            Ok(value) if value > 0 && value <= 1_000 => Some(value),
            _ => {
                return bad_request(
                    stream,
                    "parts must be a whole number between 1 and 1000",
                    "parts",
                    "parts=50",
                )
            }
        },
    };

    // Refuse before building, not after: a 5M-row sheet costs ~13s of packing before the old
    // code noticed that `parts` was too small, and the message said "超过 49 卷" when the
    // honest number is how many volumes the sheet needs. The index answers in milliseconds.
    if let Some(max) = parts {
        if let Ok(viewer) = WindowViewer::open(source, delimiter(params)) {
            let needed = (viewer.total_rows().max(1) as usize).div_ceil(limit.max(1));
            if needed > max {
                return respond_json(
                    stream,
                    422,
                    &format!(
                        r#"{{"error":{},"parameter":"parts"}}"#,
                        json_str(&format!(
                            "这张表有 {} 行，每卷 {limit} 行，需要 {needed} 卷；parts 给的是 {max}。把 parts 提到 {needed}，或分几次下载",
                            viewer.total_rows()
                        ))
                    ),
                );
            }
        }
    }

    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "export".to_string());
    let scratch = csvx_core::tempdir::TempDir::new("exportzip")?;
    let archive = scratch.path().join(format!("{stem}-parts.zip"));
    let mut writer = csvx_core::pack::ZipVolumeWriter::create(&archive, 1 << 20)?;

    let mut reader = BufReader::with_capacity(1 << 20, std::fs::File::open(source)?);
    // Records, not physical lines: a quoted field may contain newlines, and cutting there
    // produces volumes whose last row is half a row (`1,"a` / `bc"`).
    let mut header = Vec::new();
    csvx_core::csv_reader::read_record(&mut reader, &mut header)?;
    let mut line = Vec::new();
    let mut index = 0usize;
    let mut eof = false;
    loop {
        if parts.is_some_and(|max| index >= max) {
            // One probe decides whether the archive is complete or truncated.
            if csvx_core::csv_reader::read_record(&mut reader, &mut line)? > 0 {
                return respond_json(
                    stream,
                    422,
                    &format!(
                        r#"{{"error":{},"parameter":"parts"}}"#,
                        json_str(&format!(
                            "这张表超过 {index} 卷（每卷 {limit} 行）：提高 parts，或分几次下载"
                        ))
                    ),
                );
            }
            break;
        }
        let mut body = Vec::with_capacity(1 << 20);
        body.extend_from_slice(&header);
        let mut rows = 0usize;
        while rows < limit {
            if csvx_core::csv_reader::read_record(&mut reader, &mut line)? == 0 {
                eof = true;
                break;
            }
            body.extend_from_slice(&line);
            rows += 1;
        }
        if rows == 0 && index > 0 {
            break;
        }
        // A last row without a newline still ends a line, as the window path does.
        if body.last().copied() != Some(b'\n') && !body.is_empty() {
            body.push(b'\n');
        }
        index += 1;
        writer.put(&format!("{stem}-part{index}.csv"), &body)?;
        if eof {
            break;
        }
    }
    writer.finish()?;
    respond_file(
        stream,
        &archive,
        "application/zip",
        &content_disposition(&format!("{stem}-{index}卷.zip")),
    )
}

/// The CLI's name for the shared wording (see `csvx_core::errors::write_failure`).
/// Say that a job is replacing a file that already exists.
///
/// `csvx columns -o existing.csv` prints "note: overwriting existing …" before it writes; the
/// HTTP jobs did it silently, so a caller could lose a file without a word anywhere. The note
/// goes into the job's messages, which is where the UI and the CLI both read them.
fn note_overwrite(tx: &csvx_core::types::ProgressSender, target: &Path) {
    if target.exists() {
        let name = target
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| target.display().to_string());
        tx.send(ProgressEvent::Info(format!("覆盖了同名文件 {name}")))
            .ok();
    }
}

fn write_failure(path: &Path, error: &std::io::Error) -> String {
    csvx_core::errors::write_failure(path, error)
}

fn export(stream: &mut TcpStream, root: &Path, params: &HashMap<String, String>) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let limit: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(sql::DEFAULT_LIMIT)
        .min(MAX_VOLUME_ROWS);
    // Splitting a 5,000,000-row export into 100,000-row volumes needs the first row of
    // each volume, not just its size. Without `start` the only advice was "use the CLI".
    let start: usize = match params.get("start") {
        None => 0,
        Some(raw) => match raw.parse::<usize>() {
            Ok(value) => value,
            Err(_) => {
                return bad_request(
                    stream,
                    "start must be a whole number",
                    "start",
                    "start=100000",
                )
            }
        },
    };

    // Either a query, or a `where` alone (which means "SELECT * FROM t WHERE").
    // The latter is the "filter, then keep the result" workflow.
    // Export what the user sees: the grid shows the edited sheet, so a sheet with a
    // journal is materialised before exporting (`apply-edits=1` stays accepted).
    let (edit_tx, edit_rx) = std::sync::mpsc::channel::<ProgressEvent>();
    drop(edit_rx);
    let materialised = if params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
        || csvx_core::sheet::has_edits(&path)
    {
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        match csvx_core::sheet::materialize(&path, &read, &edit_tx) {
            Ok(m) => Some(m),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    } else {
        None
    };
    // An edited copy, or just a handle on the base file? `materialize` returns the latter
    // when there is nothing to apply, and only the former may keep a plain copy off the
    // byte-copy path — otherwise the engine retypes the columns (`182.90` → `182.9`).
    let edited = materialised.as_ref().is_some_and(|m| m.owned());
    let mut source: std::path::PathBuf = materialised
        .as_ref()
        .map(|m| m.path().to_path_buf())
        .unwrap_or_else(|| path.clone());

    // The engine reads CSV as UTF-8. A GBK sheet can be displayed (the reader decodes it)
    // but the SQL path refused it outright, so "I can see it" came with "I cannot export
    // it". Decode once into a scratch copy; everything below keeps working unchanged.
    let scratch = ScratchCopy::new();
    let transcoded = match params.get("sql") {
        // A caller who wrote their own SQL already chose the input handling.
        Some(_) => false,
        None => !matches!(
            csvx_core::encoding::detect(&source),
            Ok(csvx_core::encoding::TextEncoding::Utf8 { .. })
        ),
    };
    if transcoded {
        match scratch.write_utf8(&source) {
            Ok(decoded) => source = decoded,
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(
                        r#"{{"error":{},"parameter":"request"}}"#,
                        json_str(&io_error_text(&e))
                    ),
                )
            }
        }
    }

    // `archive=zip` gives the browser one download instead of one per volume. It can
    // only promise the bytes the plain-copy window already copies from disk, so a
    // filtered or retyped query is refused rather than packed into a file that no
    // longer matches the sheet.
    if params
        .get("archive")
        .map(|value| value.eq_ignore_ascii_case("zip"))
        .unwrap_or(false)
    {
        return export_zip(stream, &path, &source, params);
    }

    // `columns` selects a subset: the docs promised it, and "export only these two
    // columns" is the common hand-off case. Validate names before building SQL.
    let column_list: Option<String> = params.get("columns").and_then(|raw| {
        let names: Vec<String> = raw
            .split(',')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        if names.is_empty() {
            return None;
        }
        Some(names.join(","))
    });
    let mut statement = match params.get("sql") {
        Some(query) => query.clone(),
        None => {
            let select = match column_list {
                Some(names) => {
                    let known = match known_columns(&path, params) {
                        Ok(known) => known,
                        Err(e) => {
                            return bad_request(stream, &e.to_string(), "columns", "columns=a,b")
                        }
                    };
                    let mut quoted: Vec<String> = Vec::new();
                    for name in names.split(',') {
                        if !known.iter().any(|c| c == name) {
                            return bad_request(
                                stream,
                                &format!(
                                    "cannot export unknown column '{name}': available columns: {}",
                                    known.join(", ")
                                ),
                                "columns",
                                "columns=a,b",
                            );
                        }
                        quoted.push(format!("\"{}\"", name.replace('"', "\"\"")));
                    }
                    quoted.join(",")
                }
                None => "*".to_string(),
            };
            match filter_clause(params) {
                Some(clause) => format!("SELECT {select} FROM t WHERE {clause}"),
                None => format!("SELECT {select} FROM t"),
            }
        }
    };
    // `order` was documented but ignored here: a filtered export came back in file
    // order while the grid showed sorted rows. Apply the same clause /rows uses.
    if let Some(raw) = params.get("order") {
        match order_clause(
            raw,
            params
                .get("desc")
                .map(|v| v == "1" || v == "true")
                .unwrap_or(false),
        ) {
            Ok((clause, used)) => {
                match known_columns(&path, params) {
                    Ok(known) => {
                        if let Some(missing) = used.iter().find(|c| !known.contains(c)) {
                            return bad_request(
                                stream,
                                &format!(
                                    "cannot order by '{missing}': available columns: {}",
                                    known.join(", ")
                                ),
                                "order",
                                "order=col[:asc|desc]",
                            );
                        }
                    }
                    Err(e) => {
                        return bad_request(stream, &e.to_string(), "order", "order=col[:asc|desc]")
                    }
                }
                if !statement.contains(" ORDER BY ") {
                    statement.push(' ');
                    statement.push_str(&clause);
                }
            }
            Err(e) => return bad_request(stream, &e, "order", "order=col[:asc|desc]"),
        }
    }
    // A plain CSV copy must be a copy: going through SQL would let the engine retype
    // the columns (`-12.50` → `-12.5`, `1000` → `1000.0`) and quietly rewrite the
    // user's data. No filter, no order, no column subset, no journal, no limit hit
    // means the bytes on disk are exactly the answer.
    let wants_encoding = params
        .get("encoding")
        .map(|v| {
            !v.trim().is_empty()
                && !v.eq_ignore_ascii_case("utf-8")
                && !v.eq_ignore_ascii_case("utf8")
        })
        .unwrap_or(false);
    // `limit` is not a no-op on a plain copy: without this check `/export?limit=1000`
    // answered with the entire file (245 MB for the 5,000,000-row fixture).
    // Any positive window can be served as a byte copy: `respond_window_lines` streams the
    // rows and keeps the original bytes. The old bound (`limit < DEFAULT_LIMIT`) meant a
    // standard 100,000-row volume never took this path and went through SQL instead, which
    // retypes the columns — 182.90 came back as 182.9 in every volume but the last.
    let plain_limit: Option<usize> = params
        .get("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| *n > 0);
    if let Some(limit) = plain_limit {
        if format_is_csv(params)
            && !wants_encoding
            && !params.contains_key("where")
            && !params.contains_key("whereAny")
            && !params.contains_key("order")
            && !params.contains_key("columns")
            && !params.contains_key("sql")
        {
            // `source` is the base file, or the materialised sheet when there are edits —
            // either way the window is a copy of those bytes. Sending an edited sheet to
            // SQL retyped the *untouched* cells too (`957.60` → `957.6`), which is the same
            // corruption the empty-journal case was hiding.
            return respond_window_lines(stream, &source, start, limit, true);
        }
    }
    if format_is_csv(params)
        && !wants_encoding
        && !params.contains_key("limit")
        && !params.contains_key("where")
        && !params.contains_key("whereAny")
        && !params.contains_key("order")
        && !params.contains_key("columns")
        && !params.contains_key("sql")
        && start == 0
        && !edited
    {
        return respond_file(
            stream,
            &source,
            "text/csv; charset=utf-8",
            &content_disposition(&file_name_of(&source)),
        );
    }

    if start > 0 {
        // `query_with` wraps this in `SELECT * FROM (…) LIMIT n`, and DuckDB accepts an
        // inner OFFSET, so the offset costs no extra memory here.
        statement.push_str(&format!(" OFFSET {start}"));
    }
    match sql::query_with(&source, &statement, limit, delimiter(params)) {
        Ok(result) => {
            // JSON shapes first: they need the structured result, not the CSV text.
            let format = params
                .get("format")
                .map(|v| v.trim().to_ascii_lowercase())
                .unwrap_or_default();
            if format == "json" || format == "ndjson" {
                let object = |row: &[String]| -> String {
                    let mut fields: Vec<String> = Vec::with_capacity(result.columns.len());
                    for (index, column) in result.columns.iter().enumerate() {
                        let value = row.get(index).map(String::as_str).unwrap_or("");
                        fields.push(format!("{}:{}", json_str(column), json_str(value)));
                    }
                    format!("{{{}}}", fields.join(","))
                };
                if format == "json" {
                    let rows: Vec<String> = result.rows.iter().map(|row| object(row)).collect();
                    let body = format!("[{}]\n", rows.join(",\n"));
                    return respond_bytes(
                        stream,
                        200,
                        "application/json; charset=utf-8",
                        &export_disposition(&path, "json", export_name_encoding(params)),
                        body.as_bytes(),
                    );
                }
                let mut body = String::with_capacity(result.rows.len() * 48);
                for row in &result.rows {
                    body.push_str(&object(row));
                    body.push('\n');
                }
                return respond_bytes(
                    stream,
                    200,
                    "application/x-ndjson; charset=utf-8",
                    &export_disposition(&path, "ndjson", export_name_encoding(params)),
                    body.as_bytes(),
                );
            }
            // `format=tsv` writes tabs; everything else stays comma-separated. The
            // join helper only handles commas, so swap in the separator the format asks
            // for instead of silently answering CSV when a client asked for TSV.
            let separator = if format == "tsv" { '\t' } else { ',' };
            let join_line = |cells: &[String]| -> String {
                if separator == ',' {
                    csv_join(cells)
                } else {
                    cells.join("\t")
                }
            };
            let mut text = String::with_capacity(result.rows.len() * 32);
            text.push_str(&join_line(&result.columns));
            text.push('\n');
            for row in &result.rows {
                text.push_str(&join_line(row));
                text.push('\n');
            }
            // `format=xlsx` hands the same rows to the workbook writer; the CSV is a
            // temp file so the original and the journal stay untouched.
            if params
                .get("format")
                .map(|v| v.eq_ignore_ascii_case("xlsx"))
                .unwrap_or(false)
            {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let dir = std::env::temp_dir();
                let csv_path = dir.join(format!("csvx_export_{stamp}.csv"));
                let xlsx_path = dir.join(format!("csvx_export_{stamp}.xlsx"));
                let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
                drop(rx);
                let outcome = (|| -> io::Result<Vec<u8>> {
                    std::fs::write(&csv_path, text.as_bytes())?;
                    csvx_core::xlsx::csv_to_xlsx(
                        &csv_path,
                        &xlsx_path,
                        csvx_core::types::Delimiter::Comma,
                        &tx,
                    )
                    .map_err(|e| io::Error::other(e.to_string()))?;
                    std::fs::read(&xlsx_path)
                })();
                let _ = std::fs::remove_file(&csv_path);
                let _ = std::fs::remove_file(&xlsx_path);
                match outcome {
                    Ok(bytes) => respond_bytes(
                        stream,
                        200,
                        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                        &export_disposition(&path, "xlsx", export_name_encoding(params)),
                        &bytes,
                    ),
                    Err(e) => respond_json(
                        stream,
                        422,
                        &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                    ),
                }
            } else if format == "tsv" {
                let body = encode_export(&text, params);
                respond_bytes(
                    stream,
                    200,
                    &format!(
                        "text/tab-separated-values; charset={}",
                        export_encoding_label(params)
                    ),
                    &export_disposition(&path, "tsv", export_name_encoding(params)),
                    &body,
                )
            } else {
                if let Some((row, column)) =
                    export_unmappable(&result.columns, &result.rows, params)
                {
                    return respond_json(
                        stream,
                        422,
                        &format!(
                            r#"{{"error":{},"row":{row},"column":{}}}"#,
                            json_str(&format!(
                                "第 {row} 行的「{column}」含有该编码无法表示的字符：换一个编码（如 utf-8），或先改掉这个值"
                            )),
                            json_str(&column)
                        ),
                    );
                }
                let body = encode_export(&text, params);
                respond_bytes(
                    stream,
                    200,
                    &format!("text/csv; charset={}", export_encoding_label(params)),
                    &export_disposition(&path, "csv", export_name_encoding(params)),
                    &body,
                )
            }
        }
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":{},"parameter":"request"}}"#,
                json_str(&io_error_text(&e))
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// Quote cells the way a CSV reader expects.
fn csv_join(cells: &[String]) -> String {
    cells
        .iter()
        .map(|c| {
            if c.contains(',') || c.contains('"') || c.contains('\n') || c.contains('\r') {
                format!("\"{}\"", c.replace('"', "\"\""))
            } else {
                c.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The window a caller asked for, plus everything needed to render it.
struct RowWindow<'a> {
    path: &'a Path,
    /// Where the answer's rows really live: the same file, or its materialised copy
    /// when a journal is applied. Row ids are derived from this.
    source: &'a Path,
    statement: &'a str,
    start: u64,
    count: u64,
    /// What the client asked for, before the page cap — reported so a truncated
    /// answer is not mistaken for a complete one.
    requested: u64,
}

/// Render a window of a materialised query result, caching it by (path, SQL).
/// Horizontal paging: `start-col=` and `count-cols=` slice the columns of a window.
///
/// A 782-column sheet does not fit on any screen, so a front-end scrolls sideways. Slicing
/// here means the bytes for the columns off-screen are never built.
fn slice_columns(
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    params: &HashMap<String, String>,
) -> (Vec<String>, Vec<Vec<String>>) {
    let start = params
        .get("start-col")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    let count = params
        .get("count-cols")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(usize::MAX);
    if start == 0 && count == usize::MAX {
        return (columns, rows);
    }
    let end = columns.len().min(start.saturating_add(count));
    if start >= end {
        return (Vec::new(), rows.into_iter().map(|_| Vec::new()).collect());
    }
    let kept_columns = columns[start..end].to_vec();
    let kept_rows = rows
        .into_iter()
        .map(|row| {
            let from = start.min(row.len());
            let to = end.min(row.len());
            row[from..to].to_vec()
        })
        .collect();
    (kept_columns, kept_rows)
}

fn row_keys_json(keys: &[csvx_core::workbook::RowId]) -> String {
    use csvx_core::workbook::RowId;
    let items: Vec<String> = keys
        .iter()
        .map(|key| match key {
            RowId::Base(index) => format!("\"b:{index}\""),
            RowId::Virtual(id) => format!("\"v:{id}\""),
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Build `ORDER BY` from `order=amount:desc,id` and the legacy `desc=1`.
///
/// Two callers had their own copy of this, and one of them passed `amount:desc` straight
/// to DuckDB — the client got a raw parser error naming an SQL statement it never wrote.
/// Accepted forms: `col`, `col:asc`, `col:desc`, comma-separated. Anything with a
/// character that is not part of a column name, a comma or a direction is a 400.
fn order_clause(order: &str, default_desc: bool) -> Result<(String, Vec<String>), String> {
    let mut parts: Vec<String> = Vec::new();
    let mut columns_used: Vec<String> = Vec::new();
    for raw in order.split(',') {
        let item = raw.trim();
        if item.is_empty() {
            continue;
        }
        let (column, direction) = match item.split_once(':') {
            Some((column, direction)) => {
                let direction = direction.trim().to_ascii_lowercase();
                if !matches!(direction.as_str(), "asc" | "desc") {
                    return Err(format!(
                        "order direction must be asc or desc, not {direction:?}"
                    ));
                }
                (column.trim(), Some(direction))
            }
            None => (item, None),
        };
        let allowed = column
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
        if column.is_empty() || !allowed {
            return Err(format!(
                "order must name a column: {item:?} is not a column name (order=amount or order=amount:desc)"
            ));
        }
        let suffix = match direction {
            Some(direction) => format!(" {}", direction.to_ascii_uppercase()),
            None if default_desc => " DESC".to_string(),
            None => String::new(),
        };
        parts.push(format!("{column}{suffix}"));
        columns_used.push(column.to_string());
    }
    if parts.is_empty() {
        return Err("order is empty".to_string());
    }
    Ok((format!(" ORDER BY {}", parts.join(", ")), columns_used))
}

/// The columns this sheet has, for checking names before they reach the engine.
fn known_columns(path: &Path, params: &HashMap<String, String>) -> io::Result<Vec<String>> {
    let sidecar = Journal::sidecar(path);
    let journal = Journal::load(&sidecar)?;
    let header = workbook::base_header(path, delimiter(params))?;
    Ok(workbook::column_layout(journal.ops(), &header)?
        .into_iter()
        .map(|(name, _)| name)
        .collect())
}

/// Where a page starts and how much of it was asked for.
struct Page {
    start: u64,
    count: u64,
    requested: u64,
}

/// One filtered page, without materialising the rest.
///
/// `total` is exact only when the page reached the end of the result: a caller that gets
/// `totalExact: false` knows `total` is "at least this many", not "this many".
/// 0-based file rows of the requested filtered page, or `None` when the answer
/// would not be exact (several clauses, an order, or a journal). Callers use it to
/// address edits at the row they can actually see.
/// Matched file rows for one (file, filter) pair, kept between calls.
///
/// `/rows?where=…&rowIds=1` used to re-scan the whole file for **every** page: on a
/// 245 MB / 5,000,000-row file that is 1221 ms per page, even though the answer for a
/// later page is the same list sliced differently. The list is derived state — keyed by
/// the file's length and mtime and by the filter text, so a write invalidates it.
struct MatchIndex {
    entries: Vec<MatchEntry>,
}

struct MatchEntry {
    key: MatchKey,
    rows: std::sync::Arc<Vec<u32>>,
    used: u64,
}

#[derive(PartialEq, Eq)]
struct MatchKey {
    path: std::path::PathBuf,
    len: u64,
    mtime_ns: u128,
    clause: String,
}

const MATCH_INDEX_MAX_ENTRIES: usize = 6;

static MATCH_INDEX: std::sync::OnceLock<std::sync::Mutex<MatchIndex>> = std::sync::OnceLock::new();

fn match_index() -> &'static std::sync::Mutex<MatchIndex> {
    MATCH_INDEX.get_or_init(|| {
        std::sync::Mutex::new(MatchIndex {
            entries: Vec::new(),
        })
    })
}

fn match_key(source: &Path, clause: &str) -> Option<MatchKey> {
    let meta = std::fs::metadata(source).ok()?;
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some(MatchKey {
        path: source.to_path_buf(),
        len: meta.len(),
        mtime_ns,
        clause: clause.to_string(),
    })
}

fn cached_match_rows(key: MatchKey) -> Option<std::sync::Arc<Vec<u32>>> {
    let mut guard = match_index().lock().ok()?;
    let position = guard.entries.iter().position(|entry| entry.key == key)?;
    guard.entries[position].used = guard.entries.iter().map(|e| e.used).max().unwrap_or(0) + 1;
    Some(std::sync::Arc::clone(&guard.entries[position].rows))
}

fn store_match_rows(key: MatchKey, rows: std::sync::Arc<Vec<u32>>) {
    let Ok(mut guard) = match_index().lock() else {
        return;
    };
    let used = guard.entries.iter().map(|e| e.used).max().unwrap_or(0) + 1;
    guard.entries.push(MatchEntry { key, rows, used });
    if guard.entries.len() > MATCH_INDEX_MAX_ENTRIES {
        guard.entries.sort_by_key(|entry| entry.used);
        let drop_count = guard.entries.len() - MATCH_INDEX_MAX_ENTRIES;
        guard.entries.drain(0..drop_count);
    }
}

/// 0-based file rows of one page of a **sorted** view, in display order.
///
/// DuckDB cannot report the source line (`file_row_number` is rejected by the bundled
/// reader), so the sort is redone here with the same comparison rules and the file rows
/// travel with it. Ties keep file order, which is what the grid shows.
fn ordered_page_row_ids(
    source: &Path,
    params: &HashMap<String, String>,
    start: u64,
    count: u64,
) -> Option<Vec<u64>> {
    if csvx_core::sheet::has_edits(source) {
        return None;
    }
    let raw = params.get("order")?;
    let desc = params
        .get("desc")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    if params.contains_key("whereAny") || params.contains_key("sql") {
        return None;
    }
    // A `where` runs before the sort, which is exactly what the grid shows: filter, then
    // sort, then page. Every `|` clause must match, as in `/filter`.
    let mut specs: Vec<csvx_core::filter::FilterSpec> = Vec::new();
    if let Some(expression) = params.get("where") {
        let clauses: Vec<&str> = expression
            .split('|')
            .map(str::trim)
            .filter(|clause| !clause.is_empty())
            .collect();
        if clauses.is_empty() {
            return None;
        }
        for clause in clauses {
            match csvx_core::filter::FilterSpec::parse(clause) {
                Ok(spec) => specs.push(spec),
                Err(_) => return None,
            }
        }
    }
    let known = known_columns(source, params).ok()?;
    let mut keys: Vec<csvx_core::orderscan::SortKey> = Vec::new();
    for item in raw.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let (column, direction) = match item.split_once(':') {
            Some((column, direction)) => {
                (column.trim(), Some(direction.trim().to_ascii_lowercase()))
            }
            None => (item, None),
        };
        let positions: Vec<usize> = known
            .iter()
            .enumerate()
            .filter(|(_, name)| name.as_str() == column)
            .map(|(index, _)| index)
            .collect();
        if positions.len() != 1 {
            return None;
        }
        let descending = match direction.as_deref() {
            Some("desc") => true,
            Some("asc") => false,
            Some(_) => return None,
            None => desc,
        };
        keys.push(csvx_core::orderscan::SortKey {
            column: positions[0],
            descending,
        });
    }
    if keys.is_empty() {
        return None;
    }
    csvx_core::orderscan::ordered_rows(
        source,
        delimiter(params),
        &keys,
        &specs,
        count as usize,
        start as usize,
    )
    .ok()
}

fn filtered_page_row_ids(
    path: &Path,
    params: &HashMap<String, String>,
    start: u64,
    count: u64,
) -> Option<Vec<u64>> {
    row_ids_for(path, params, start, count, true)
}

/// Same answer, but `source` may already be the materialised copy of an edited sheet
/// (it carries no journal of its own, so the `has_edits` guard would wrongly refuse).
fn row_ids_for(
    source: &Path,
    params: &HashMap<String, String>,
    start: u64,
    count: u64,
    plain_file: bool,
) -> Option<Vec<u64>> {
    // A sort reorders the page, so the Nth row of the answer is not the Nth match in
    // the file: no exact mapping exists yet, and a guess must not be returned.
    if params.contains_key("order") || (plain_file && csvx_core::sheet::has_edits(source)) {
        return None;
    }
    let expression = params
        .get("where")
        .map(String::as_str)
        .or_else(|| params.get("whereAny").map(String::as_str))?;
    let specs: Vec<FilterSpec> = expression
        .split('|')
        .map(str::trim)
        .filter(|clause| !clause.is_empty())
        .map(FilterSpec::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if specs.is_empty() {
        return None;
    }
    // `whereAny` is OR: the page is still "matches, in file order", so it maps like the
    // AND case — it just needs the any-clause scan.
    let any_clause = params.contains_key("whereAny");
    // One scan per (file, filter) instead of one per page: the first call pays for the
    // whole file, every later page is a slice of the cached list.
    let key = match_key(source, expression)?;
    let rows = match cached_match_rows(match_key(source, expression)?) {
        Some(rows) => rows,
        None => {
            let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
            drop(rx);
            let scanned = if any_clause {
                csvx_core::filter::scan_any_with_budget(
                    source,
                    delimiter(params),
                    &specs,
                    usize::MAX,
                    Some(std::time::Duration::from_millis(query_timeout_ms())),
                    &tx,
                )
            } else {
                csvx_core::filter::scan_multi_with_budget(
                    source,
                    delimiter(params),
                    &specs,
                    usize::MAX,
                    Some(std::time::Duration::from_millis(query_timeout_ms())),
                    &tx,
                )
            }
            .ok()?;
            let rows: Vec<u32> = scanned
                .rows
                .iter()
                .map(|row| u32::try_from(*row).unwrap_or(u32::MAX))
                .collect();
            let rows = std::sync::Arc::new(rows);
            store_match_rows(key, std::sync::Arc::clone(&rows));
            rows
        }
    };
    Some(
        rows.iter()
            .skip(start as usize)
            .take(count as usize)
            .map(|row| u64::from(*row))
            .collect(),
    )
}

fn respond_filtered_page(
    stream: &mut TcpStream,
    path: &Path,
    params: &HashMap<String, String>,
    statement: &str,
    page: Page,
    parameter: &str,
) -> io::Result<()> {
    let Page {
        start,
        count,
        requested,
    } = page;
    let result = match sql::query_with_timeout(
        path,
        statement,
        count as usize + 1,
        delimiter(params),
        query_timeout_ms(),
    ) {
        Ok(result) => result,
        Err(e) if e.kind() == io::ErrorKind::TimedOut => {
            return respond_json(
                stream,
                504,
                &format!(
                    r#"{{"error":{},"parameter":{},"hint":{}}}"#,
                    json_str(TIMEOUT_ERROR),
                    json_str(parameter),
                    json_str(TIMEOUT_HINT)
                ),
            )
        }
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => {
            return respond_json(
                stream,
                400,
                &format!(
                    r#"{{"error":"the filter could not be run","parameter":{},"hint":{},"detail":{}}}"#,
                    json_str(parameter),
                    json_str(if parameter == "order" {
                        "order=col[:asc|desc], comma-separated"
                    } else {
                        "where=<column=value>, repeat with | for AND"
                    }),
                    json_str(&io_error_text(&e))
                ),
            )
        }
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let mut rows = result.rows;
    let has_more = rows.len() as u64 > count;
    if has_more {
        rows.truncate(count as usize);
    }
    let exact = !has_more;
    let total = if exact {
        start + rows.len() as u64
    } else {
        start + count
    };
    let projected = match requested_columns(params) {
        None => (result.columns.clone(), rows.clone()),
        Some(wanted) => match project_window(&result.columns, &rows, &wanted) {
            Ok(pair) => pair,
            Err(e) => return bad_request(stream, &e, "columns", "columns=a,b,c"),
        },
    };
    let (display_columns, display_rows) = slice_columns(projected.0, projected.1, params);
    let cols: Vec<String> = display_columns.iter().map(|c| json_str(c)).collect();
    let body: Vec<String> = display_rows
        .iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
            format!("[{}]", cells.join(","))
        })
        .collect();
    let frozen: Vec<String> = csvx_core::layout::Layout::load(path)
        .map(|l| {
            let prefix = l.frozen_prefix(&display_columns);
            display_columns
                .iter()
                .take(prefix)
                .map(|c| json_str(c))
                .collect()
        })
        .unwrap_or_default();
    // A filtered page's rows are not `start + i` of the base file, so an editor that
    // addresses cells by page position would write to the wrong row. `rowIds=1` asks
    // for the real 0-based file rows of exactly these page rows; it is only offered
    // where the answer is exact — one clause, file order, no journal — and callers
    // that do not ask pay nothing.
    let row_ids = if params
        .get("rowIds")
        .is_some_and(|v| v == "1" || v == "true")
    {
        let ids = filtered_page_row_ids(path, params, start, display_rows.len() as u64)
            .or_else(|| ordered_page_row_ids(path, params, start, display_rows.len() as u64));
        match ids {
            Some(ids) => format!(
                r#","rowIds":[{}]"#,
                ids.iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            None => String::new(),
        }
    } else {
        String::new()
    };
    let _ = &row_ids;
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"start":{start},"count":{},"requested":{requested},"limit":{MAX_ROWS_PER_REQUEST},"total":{total},"totalExact":{exact},"hasMore":{has_more},"pastEnd":{},"columns":[{}],"frozenColumns":[{}],"rows":[{}]{row_ids},"edited":false,"operations":0}}"#,
            display_rows.len(),
            exact && total > 0 && start >= total,
            cols.join(","),
            frozen.join(","),
            body.join(",")
        ),
    )
}

/// `columns=a,b,c` narrows a window to those columns, in that order.
///
/// A 782-column row is 3.6 KB of JSON; a client that renders three columns should not
/// pay for the other 779. Unknown names are refused rather than silently dropped.
fn requested_columns(params: &HashMap<String, String>) -> Option<Vec<String>> {
    params.get("columns").map(|value| {
        value
            .split(',')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect::<Vec<_>>()
    })
}

fn project_window(
    columns: &[String],
    rows: &[Vec<String>],
    wanted: &[String],
) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let mut slots = Vec::with_capacity(wanted.len());
    for name in wanted {
        match columns.iter().position(|c| c == name) {
            Some(slot) => slots.push(slot),
            None => {
                return Err(format!(
                    "column '{name}' is not in this sheet; available: {}",
                    columns.join(", ")
                ))
            }
        }
    }
    let picked_columns = slots.iter().map(|i| columns[*i].clone()).collect();
    let picked_rows = rows
        .iter()
        .map(|row| {
            slots
                .iter()
                .map(|slot| row.get(*slot).cloned().unwrap_or_default())
                .collect()
        })
        .collect();
    Ok((picked_columns, picked_rows))
}

fn respond_rows_from_cache(
    stream: &mut TcpStream,
    cache: &ResultCache,
    window: RowWindow<'_>,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let RowWindow {
        path,
        source,
        statement,
        start,
        count,
        requested,
    } = window;
    let delimiter = delimiter(params);
    let row_ids_param = params
        .get("rowIds")
        .is_some_and(|value| value == "1" || value == "true");
    let row_ids_source = source;
    let row_ids_json = |rows_count: usize| -> String {
        if !row_ids_param {
            return String::new();
        }
        let ids = row_ids_for(row_ids_source, params, start, rows_count as u64, false)
            .or_else(|| ordered_page_row_ids(row_ids_source, params, start, rows_count as u64));
        match ids {
            Some(ids) => format!(
                r#","rowIds":[{}]"#,
                ids.iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            None => String::new(),
        }
    };
    let loaded = cache.get_or_load(path, statement, delimiter, || {
        sql::collect(path, statement, delimiter, cache.row_cap())
    });
    match loaded {
        Ok(cached) => {
            // Past the cached prefix the window is not in memory. The statement is
            // still a valid SELECT, so the engine can answer this one page directly;
            // refusing the request (the old 422) made deep scrolling impossible on
            // any result wider than the cache cap.
            let (rows, has_more, total_exact) =
                match cached.try_window(start as usize, count as usize) {
                    Some(w) => (w.0, w.1, cached.total() < cache.row_cap()),
                    None => {
                        let paged = format!(
                            "{statement} LIMIT {} OFFSET {start}",
                            count.saturating_add(1)
                        );
                        match sql::query_with_timeout(
                            path,
                            &paged,
                            count as usize + 1,
                            delimiter,
                            query_timeout_ms(),
                        ) {
                            Ok(result) => {
                                let mut fetched = result.rows;
                                let more = fetched.len() > count as usize;
                                fetched.truncate(count as usize);
                                (fetched, more, false)
                            }
                            Err(e) => {
                                return respond_json(
                                    stream,
                                    422,
                                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                                )
                            }
                        }
                    }
                };
            let projected = match requested_columns(params) {
                None => (cached.columns.clone(), rows.clone()),
                Some(wanted) => match project_window(&cached.columns, &rows, &wanted) {
                    Ok(pair) => pair,
                    Err(e) => return bad_request(stream, &e, "columns", "columns=a,b,c"),
                },
            };
            let (display_columns, display_rows) = slice_columns(projected.0, projected.1, params);
            let cols: Vec<String> = display_columns.iter().map(|c| json_str(c)).collect();
            // The same context the plain window carries: a client should be able to
            // render frozen columns and say "edits applied" whichever path answered.
            let frozen: Vec<String> = csvx_core::layout::Layout::load(path)
                .map(|l| {
                    let prefix = l.frozen_prefix(&cached.columns);
                    cached
                        .columns
                        .iter()
                        .take(prefix)
                        .map(|c| json_str(c))
                        .collect()
                })
                .unwrap_or_default();
            let edited = csvx_core::sheet::has_edits(path);
            let operations = Journal::load(&Journal::sidecar(path))
                .map(|j| j.len())
                .unwrap_or(0);
            let body_rows: Vec<String> = display_rows
                .iter()
                .map(|row| {
                    let cells: Vec<String> = row.iter().map(|c| json_str(c)).collect();
                    format!("[{}]", cells.join(","))
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(
                    // Same fields the plain path reports: a client that reads one window
                    // shape should not need a second parser for the filtered one.
                    r#"{{"start":{start},"count":{},"requested":{requested},"limit":{MAX_ROWS_PER_REQUEST},"total":{},"totalExact":{total_exact},"hasMore":{},"columns":[{}],"frozenColumns":[{}],"rows":[{}]{},"edited":{edited},"operations":{operations}}}"#,
                    rows.len(),
                    cached.total(),
                    has_more,
                    cols.join(","),
                    frozen.join(","),
                    body_rows.join(","),
                    row_ids_json(body_rows.len())
                ),
            )
        }
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":{},"parameter":"request"}}"#,
                json_str(&io_error_text(&e))
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

fn search(stream: &mut TcpStream, root: &Path, params: &HashMap<String, String>) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(query) = params.get("q").filter(|q| !q.is_empty()) else {
        return bad_request(stream, "没有给搜索词", "q", "q 用要搜索的文字");
    };
    let mut spec = SearchSpec::new(query.clone());
    if let Some(columns) = params.get("columns").filter(|c| !c.is_empty()) {
        spec.columns = columns
            .split(',')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
    }
    spec.regex = params.get("regex").is_some_and(|v| v == "1" || v == "true");
    spec.case_sensitive = params
        .get("case")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    spec.whole_cell = params
        .get("exact")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);

    let limit: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000)
        .min(MAX_ROWS_PER_REQUEST as usize * 10);
    let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
    drop(rx);
    // `apply-edits=1` searches the edited sheet; its row numbers then match /rows.
    let materialised = if params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
    {
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        match csvx_core::sheet::materialize(&path, &read, &tx) {
            Ok(m) => Some(m),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    } else {
        None
    };
    let source: std::path::PathBuf = materialised
        .as_ref()
        .map(|m| m.path().to_path_buf())
        .unwrap_or_else(|| path.clone());
    let budget = std::time::Duration::from_millis(query_timeout_ms());
    let cursor: usize = match params.get("cursor") {
        None => 0,
        Some(raw) => match raw.parse() {
            Ok(n) => n,
            Err(_) => {
                return bad_request(
                    stream,
                    "cursor must be a non-negative checkpoint number",
                    "cursor",
                    "pass the `next` value from the previous page",
                )
            }
        },
    };
    let page = csvx_core::search::search_page(
        &source,
        delimiter(params),
        &spec,
        limit,
        Some(budget),
        csvx_core::csv_reader::QuoteStyle::Rfc4180,
        cursor,
        &tx,
    )
    .or_else(|e| {
        if e.kind() == io::ErrorKind::InvalidInput {
            csvx_core::search::search_fast(
                &source,
                delimiter(params),
                &spec,
                limit,
                Some(budget),
                csvx_core::csv_reader::QuoteStyle::Rfc4180,
                &tx,
            )
            .map(|result| (result, None))
        } else {
            Err(e)
        }
    });
    match page {
        Ok((result, next)) => {
            let rows: Vec<String> = result.row_numbers().iter().map(|n| n.to_string()).collect();
            let cols: Vec<String> = result.columns.iter().map(|c| json_str(c)).collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"scanned":{},"matched":{},"truncated":{},"source":{},"columns":[{}],"rows":[{}],"next":{},"partial":{}}}"#,
                    result.scanned,
                    result.matched,
                    result.truncated,
                    json_str(if materialised.is_some() {
                        "edited"
                    } else {
                        "file"
                    }),
                    cols.join(","),
                    rows.join(","),
                    next.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
                    next.is_some()
                ),
            )
        }
        Err(e) if e.kind() == io::ErrorKind::TimedOut => respond_json(
            stream,
            504,
            &format!(
                r#"{{"error":{},"parameter":"q","hint":{}}}"#,
                json_str(TIMEOUT_ERROR),
                json_str("narrow columns= or pass limit=: the scan stopped at its time budget")
            ),
        ),
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":{},"parameter":"request"}}"#,
                json_str(&io_error_text(&e))
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// `GET /footprint?dir=.` —— **只读**列出这个目录里有什么、各多大，供界面判断「哪些是 csvx 留的」。
///
/// 与 `/files` 的区别：`/files` 按扩展名过滤（只给你能打开的表），这里**什么都列**——
/// `.idx` / `.journal` / `utf8-*/` 产物目录都要看见，否则用户永远不知道盘上多了什么。
/// 不删、不写，唯一能力就是「说出来」。
fn footprint_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let dir = match params.get("dir") {
        None => root.to_path_buf(),
        Some(rel) => {
            let rel = rel.trim_start_matches(['/', '\\']);
            let candidate = if rel.is_empty() {
                root.to_path_buf()
            } else {
                root.join(rel)
            };
            match candidate.canonicalize() {
                Ok(p) if p.starts_with(root) && p.is_dir() => p,
                _ => {
                    return respond_json(
                        stream,
                        400,
                        &format!(
                            r#"{{"error":"dir must be a directory inside root","parameter":"dir","hint":{}}}"#,
                            json_str("pass a subdirectory relative to the served root")
                        ),
                    )
                }
            }
        }
    };
    let mut entries = Vec::new();
    let mut total = 0u64;
    let cap = 5000usize;
    let mut truncated = false;
    // 一层目录 + 两层（批量转换的 `utf8-…/`），足够覆盖 csvx 自己写的东西，也不至于把大目录走穿。
    let mut stack = vec![(dir.clone(), 0usize)];
    while let Some((current, depth)) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in read.flatten() {
            if entries.len() >= cap {
                truncated = true;
                break;
            }
            let path = entry.path();
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.is_dir() {
                if depth < 1 {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            let Ok(relative) = path.strip_prefix(&dir) else {
                continue;
            };
            let bytes = metadata.len();
            total += bytes;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            entries.push(format!(
                r#"{{"path":{},"bytes":{},"modified":{}}}"#,
                json_str(&relative.to_string_lossy()),
                bytes,
                modified
            ));
        }
        if truncated {
            break;
        }
    }
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"dir":{},"total":{},"count":{},"truncated":{},"files":[{}]}}"#,
            json_str(&{
                let relative = dir
                    .strip_prefix(root)
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                if relative.is_empty() {
                    ".".to_string()
                } else {
                    relative
                }
            }),
            total,
            entries.len(),
            truncated,
            entries.join(",")
        ),
    )
}

fn app_status(stream: &mut TcpStream, root: &Path) -> io::Result<()> {
    if std::env::var("CSVX_APP_MODE").ok().as_deref() != Some("1") {
        return respond_json(stream, 200, r#"{"app":false}"#);
    }
    let folder = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    respond_json(
        stream,
        200,
        &format!(r#"{{"app":true,"folder":{}}}"#, json_str(folder)),
    )
}

fn app_pages() -> &'static Mutex<HashSet<String>> {
    static PAGES: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    PAGES.get_or_init(|| Mutex::new(HashSet::new()))
}

static APP_EXIT_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn app_page(stream: &mut TcpStream, params: &HashMap<String, String>) -> io::Result<()> {
    if std::env::var("CSVX_APP_MODE").ok().as_deref() != Some("1") {
        return respond_json(
            stream,
            400,
            r#"{"error":"页面登记只在双击应用里可用","parameter":"action","hint":"请双击 csvx.app 打开工作台"}"#,
        );
    }
    let action = params.get("action").map(String::as_str).unwrap_or("open");
    let id = match params.get("id").filter(|v| !v.is_empty()) {
        Some(id) => id.clone(),
        None => {
            return respond_json(
                stream,
                400,
                r#"{"error":"缺少页面 id","parameter":"id","hint":"重新加载页面，或重新运行 app"}"#,
            )
        }
    };
    let mut pages = app_pages().lock().unwrap_or_else(|e| e.into_inner());
    match action {
        "open" => {
            pages.insert(id);
            APP_EXIT_PENDING.store(false, std::sync::atomic::Ordering::SeqCst);
            respond_json(stream, 200, r#"{"ok":true}"#)
        }
        "close" => {
            let was_last = pages.remove(&id) && pages.is_empty();
            drop(pages);
            if was_last && !APP_EXIT_PENDING.swap(true, std::sync::atomic::Ordering::SeqCst) {
                // A reload sends pagehide before the new page can register. Hold for a
                // short grace period; any open page cancels the exit.
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    if APP_EXIT_PENDING.load(std::sync::atomic::Ordering::SeqCst) {
                        request_shutdown();
                    }
                });
            }
            respond_json(stream, 200, r#"{"ok":true}"#)
        }
        _ => respond_json(
            stream,
            400,
            r#"{"error":"action must be open or close","parameter":"action","hint":"action=open or action=close"}"#,
        ),
    }
}

fn app_switch(stream: &mut TcpStream) -> io::Result<()> {
    if std::env::var("CSVX_APP_MODE").ok().as_deref() != Some("1") {
        return respond_json(
            stream,
            400,
            r#"{"error":"这个入口只在双击应用里可用","parameter":"app","hint":"请双击 csvx.app 打开工作台"}"#,
        );
    }
    let folder = match crate::commands::app::choose_folder_for_switch() {
        Ok(folder) => folder,
        Err(message) => {
            return respond_json(
                stream,
                400,
                &format!(
                    r#"{{"error":{},"parameter":"folder","hint":{}}}"#,
                    json_str(&message),
                    json_str("重新点一次「换文件夹」，或继续用当前文件夹")
                ),
            )
        }
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            return respond_json(
                stream,
                500,
                &format!(
                    r#"{{"error":{}}}"#,
                    json_str(&format!("找不到当前程序：{e}"))
                ),
            )
        }
    };
    // The replacement app owns the new folder on a *chosen* port and does not open its own
    // browser: the old page navigates to it after showing a transition message, so there is
    // one window and one process at the end, not one more of each per switch.
    let port = match crate::commands::app::free_port() {
        Ok(port) => port,
        Err(message) => {
            return respond_json(
                stream,
                500,
                &format!(r#"{{"error":{}}}"#, json_str(&message)),
            )
        }
    };
    let spawned = std::process::Command::new(exe)
        .arg("app")
        .env("CSVX_APP_DIR", &folder)
        .env("CSVX_APP_PORT", port.to_string())
        .env("CSVX_APP_NO_OPEN", "1")
        .spawn();
    if let Err(e) = spawned {
        return respond_json(
            stream,
            500,
            &format!(
                r#"{{"error":{},"hint":{}}}"#,
                json_str(&format!("打不开新工作台：{e}")),
                json_str("继续用当前文件夹；关闭这个窗口后再双击 csvx.app 试试")
            ),
        );
    }
    // Ready means the new listener accepts connections. Waiting here is what lets the old
    // page navigate without a gap in which neither the old nor the new page works.
    let ready = (0..40).any(|_| {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            true
        } else {
            std::thread::sleep(std::time::Duration::from_millis(50));
            false
        }
    });
    if !ready {
        return respond_json(
            stream,
            500,
            &format!(
                r#"{{"error":{},"hint":{}}}"#,
                json_str("新工作台没有在 2 秒内就绪"),
                json_str("继续用当前文件夹；关闭这个窗口后再双击 csvx.app 试试")
            ),
        );
    }
    let base = format!("http://127.0.0.1:{port}/");
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"ok":true,"base":{},"message":{},"folder":{}}}"#,
            json_str(&base),
            json_str("已换到新文件夹，正在切换窗口。"),
            json_str(folder.file_name().and_then(|n| n.to_str()).unwrap_or(""))
        ),
    )?;
    // Give the browser time to paint the notice and navigate, then retire this old app.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        std::process::exit(0);
    });
    Ok(())
}

fn files(stream: &mut TcpStream, root: &Path, params: &HashMap<String, String>) -> io::Result<()> {
    // `dir` is optional and defaults to the root itself.
    let dir = match params.get("dir") {
        None => root.to_path_buf(),
        Some(rel) => {
            let rel = rel.trim_start_matches(['/', '\\']);
            let candidate = if rel.is_empty() {
                root.to_path_buf()
            } else {
                root.join(rel)
            };
            match candidate.canonicalize() {
                Ok(p) if p.starts_with(root) && p.is_dir() => p,
                _ => {
                    return respond_json(
                        stream,
                        400,
                        &format!(
                            r#"{{"error":"dir must be a directory inside root","parameter":"dir","hint":{}}}"#,
                            json_str("pass a subdirectory relative to the served root")
                        ),
                    )
                }
            }
        }
    };
    let exts = params
        .get("ext")
        .cloned()
        .unwrap_or_else(|| "csv,tsv,txt,gz,zst,zip,bz2,xz".to_string());
    let limit: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(200)
        .min(10_000);

    match listing::list(&dir, &exts, limit) {
        Ok(list) => {
            let items: Vec<String> = list
                .files
                .iter()
                .map(|f| {
                    format!(
                        r#"{{"path":{},"bytes":{},"modified":{}}}"#,
                        json_str(&f.relative),
                        f.bytes,
                        f.modified_secs
                    )
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"root":{},"truncated":{},"total":{},"files":[{}]}}"#,
                    json_str(&list.root.to_string_lossy()),
                    list.truncated,
                    list.total,
                    items.join(",")
                ),
            )
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

fn filter(stream: &mut TcpStream, root: &Path, params: &HashMap<String, String>) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(expr) = params.get("where") else {
        return respond_json(
            stream,
            400,
            &format!(
                r#"{{"error":"where is required","parameter":"where","hint":{}}}"#,
                json_str("pass where=city=CDMX (ops: = != ~ > >= < <= empty notempty in)")
            ),
        );
    };
    // Several clauses joined by `|` mean AND (the UI's "all of" mode). The single-spec
    // scanner below cannot express that, so an exact count comes from the same SQL
    // predicate builder `/rows` uses; one clause keeps the paging scan.
    if expr.contains('|') {
        return filter_count_joined(stream, &path, expr, params);
    }
    let spec = match FilterSpec::parse(expr) {
        Ok(s) => s,
        Err(e) => return respond_json(stream, 400, &format!(r#"{{"error":{}}}"#, json_str(&e))),
    };
    let limit: usize = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000)
        .min(MAX_ROWS_PER_REQUEST as usize * 10);
    let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
    drop(rx);
    // `apply-edits=1` scans the edited sheet: its row numbers then match /rows, which is what
    // a caller paging the filtered result needs after inserts and deletes.
    let materialised = if params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
    {
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        match csvx_core::sheet::materialize(&path, &read, &tx) {
            Ok(m) => Some(m),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    } else {
        None
    };
    let source: std::path::PathBuf = materialised
        .as_ref()
        .map(|m| m.path().to_path_buf())
        .unwrap_or_else(|| path.clone());
    // The same budget /query already honours: a filtered scan over a huge sheet has no
    // cancel button once the request is in flight.
    let budget = std::time::Duration::from_millis(query_timeout_ms());
    // A resumable page: `cursor` is the checkpoint the previous page stopped at. Files
    // too small (or not UTF-8) for the parallel scan fall back to a complete scan with
    // no cursor, which is the old behaviour and never worse.
    let cursor: usize = match params.get("cursor") {
        None => 0,
        Some(raw) => match raw.parse() {
            Ok(n) => n,
            Err(_) => {
                return bad_request(
                    stream,
                    "cursor must be a non-negative checkpoint number",
                    "cursor",
                    "pass the `next` value from the previous page",
                )
            }
        },
    };
    drop(tx);
    let request = csvx_core::ops::FilterRequest {
        path: source.clone(),
        delimiter: delimiter(params),
        spec,
        limit,
        budget: Some(budget),
    };
    match request.execute_page(cursor) {
        Ok((result, next)) => {
            let rows: Vec<String> = result.rows.iter().map(|n| n.to_string()).collect();
            respond_json(
                stream,
                200,
                &format!(
                    r#"{{"scanned":{},"matched":{},"truncated":{},"source":{},"rows":[{}],"next":{},"partial":{}}}"#,
                    result.scanned,
                    result.matched,
                    result.truncated,
                    json_str(if materialised.is_some() {
                        "edited"
                    } else {
                        "file"
                    }),
                    rows.join(","),
                    next.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
                    next.is_some()
                ),
            )
        }
        Err(e) if e.kind() == io::ErrorKind::TimedOut => respond_json(
            stream,
            504,
            &format!(
                r#"{{"error":{},"parameter":"where","hint":{}}}"#,
                json_str(TIMEOUT_ERROR),
                json_str(TIMEOUT_HINT)
            ),
        ),
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

/// `GET /formula` evaluates one expression for a row, read-only. A1-style
/// `=SUM(B2:B10)` ranges keep Excel meaning (literal 1-based rows); anything else
/// goes to the workbook formula engine, whose column names are the sheet's own.
fn formula_endpoint(
    stream: &mut TcpStream,
    root: &Path,
    params: &HashMap<String, String>,
) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let Some(raw) = params.get("expr") else {
        return bad_request(
            stream,
            "expr is required",
            "expr",
            "expr==SUM(B2:B10) or =[amount]*2",
        );
    };
    let expr = raw.trim();
    let expr = expr.strip_prefix('=').unwrap_or(expr).trim();
    if expr.is_empty() {
        return bad_request(
            stream,
            "公式表达式是空的",
            "expr",
            "expr 用算式，例如 expr==SUM(B2:B10)",
        );
    }
    let row: u64 = params
        .get("row")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .max(1);
    let sheet = match csvx_core::sheet::Sheet::open(
        &path,
        csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        },
    ) {
        Ok(sheet) => sheet,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let columns = match sheet.columns() {
        Ok(columns) => columns,
        Err(e) => {
            return respond_json(
                stream,
                422,
                &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
            )
        }
    };
    let total = sheet.rows().unwrap_or(0);
    if total == 0 {
        return bad_request(
            stream,
            "this sheet has no rows to evaluate against",
            "expr",
            "expr==SUM(B2:B10)",
        );
    }
    let answer = if let Some((function, column)) = parse_whole_column(expr, &columns) {
        match eval_whole_column(&path, params, &function, &column) {
            Ok(value) => value,
            Err(message) => return bad_request(stream, &message, "expr", "expr==SUM(B2:B10)"),
        }
    } else if let Some(range) = parse_a1_range(expr) {
        match eval_a1_range(&sheet, &columns, total, &range) {
            Ok(value) => value,
            Err(message) => return bad_request(stream, &message, "expr", "expr==SUM(B2:B10)"),
        }
    } else if let Some(cell) = parse_a1_cell(expr) {
        match eval_a1_cell(&sheet, &columns, total, &cell) {
            Ok(value) => value,
            Err(message) => return bad_request(stream, &message, "expr", "expr==SUM(B2:B10)"),
        }
    } else {
        let row_number = row.min(total) - 1;
        let row_cells = match sheet.window(row_number, 1) {
            Ok(window) => window.rows.into_iter().next().unwrap_or_default(),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        };
        let map: std::collections::HashMap<String, String> = columns
            .iter()
            .cloned()
            .zip(row_cells.iter().cloned())
            .collect();
        match csvx_core::formula::Formula::parse(expr) {
            Ok(formula) => match formula.eval_at(&map, &columns, &Default::default(), row_number) {
                csvx_core::formula::Value::Error => {
                    return respond_json(
                        stream,
                        422,
                        &format!(
                            r#"{{"error":{}}}"#,
                            json_str(&format!("{expr} could not be computed for this row"))
                        ),
                    )
                }
                value => value.render(),
            },
            Err(message) => return bad_request(stream, &message, "expr", "expr==SUM(B2:B10)"),
        }
    };
    respond_json(
        stream,
        200,
        &format!(
            r#"{{"expression":{},"row":{},"value":{},"readonly":true}}"#,
            json_str(raw),
            row.min(total),
            json_str(&answer)
        ),
    )
}

/// `sum(amount)` — a whole-column aggregate, which the engine computes from the
/// cached aggregate sidecar instead of a per-row state pass.
fn parse_whole_column(expr: &str, columns: &[String]) -> Option<(String, String)> {
    let open = expr.find('(')?;
    let function = expr[..open].trim().to_ascii_lowercase();
    if !matches!(
        function.as_str(),
        "sum" | "average" | "avg" | "min" | "max" | "count"
    ) {
        return None;
    }
    let inner = expr[open + 1..].trim().strip_suffix(')')?.trim();
    if inner.contains(':') {
        return None;
    }
    let column = columns
        .iter()
        .find(|candidate| candidate.eq_ignore_ascii_case(inner))?;
    Some((function, column.clone()))
}

fn eval_whole_column(
    path: &std::path::Path,
    params: &HashMap<String, String>,
    function: &str,
    column: &str,
) -> Result<String, String> {
    let formula = csvx_core::formula::Formula::parse(&format!("{function}([{column}])"))?;
    let needs = formula.row_needs();
    let totals = csvx_core::formula::column_totals(
        path,
        delimiter(params),
        csvx_core::csv_reader::QuoteStyle::Rfc4180,
        &needs,
    )
    .map_err(|e| e.to_string())?;
    let value = match function {
        "sum" => totals.plain.get(column).map(|(sum, _)| *sum).unwrap_or(0.0),
        "count" => totals
            .plain
            .get(column)
            .map(|(_, count)| *count as f64)
            .unwrap_or(0.0),
        "min" | "max" => {
            let upper = function.to_ascii_uppercase();
            return Err(format!(
                "whole-column {function}({column}) is not available; write a range like ={upper}(B2:B1001)"
            ));
        }
        _ => {
            let (sum, count) = totals.plain.get(column).copied().unwrap_or((0.0, 0));
            if count == 0 {
                return Err(format!("{column} has no numeric values"));
            }
            sum / count as f64
        }
    };
    Ok(render_number(value))
}

struct A1Cell {
    column: usize,
    row: u64,
}

struct A1Range {
    function: String,
    first: A1Cell,
    last: A1Cell,
}

/// `B2` — column letters then 1-based row digits.
fn parse_a1_cell(text: &str) -> Option<A1Cell> {
    let letters: String = text
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if letters.is_empty()
        || letters.len() != text.len() - text.chars().filter(|c| c.is_ascii_digit()).count()
    {
        return None;
    }
    let digits = &text[letters.len()..];
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut column = 0usize;
    for ch in letters.to_ascii_uppercase().chars() {
        column = column.checked_mul(26)? + (ch as usize - 'A' as usize + 1);
    }
    Some(A1Cell {
        column,
        row: digits.parse().ok()?,
    })
}

fn parse_a1_range(expr: &str) -> Option<A1Range> {
    let open = expr.find('(')?;
    let function = expr[..open].trim().to_ascii_lowercase();
    if !matches!(
        function.as_str(),
        "sum" | "average" | "avg" | "min" | "max" | "count" | "counta"
    ) {
        return None;
    }
    let inner = expr[open + 1..].trim().strip_suffix(')')?.trim();
    let (a, b) = inner.split_once(':')?;
    let first = parse_a1_cell(a.trim())?;
    let last = parse_a1_cell(b.trim())?;
    Some(A1Range {
        function,
        first,
        last,
    })
}

fn eval_a1_range(
    sheet: &csvx_core::sheet::Sheet,
    columns: &[String],
    total: u64,
    range: &A1Range,
) -> Result<String, String> {
    let col_start = range.first.column.min(range.last.column);
    let col_end = range.first.column.max(range.last.column);
    if col_start == 0 || col_end > columns.len() {
        return Err(format!(
            "column {} is outside A..{} ({} columns)",
            col_end,
            column_letters(columns.len()),
            columns.len()
        ));
    }
    let row_start = range.first.row.min(range.last.row);
    let row_end = range.first.row.max(range.last.row);
    if row_start > total {
        return Err(format!("row {row_start} is outside 1..={total}"));
    }
    let count = row_end.min(total) - row_start + 1;
    let window = sheet
        .window(row_start - 1, count)
        .map_err(|e| e.to_string())?;
    let mut numbers: Vec<f64> = Vec::new();
    let mut non_empty = 0u64;
    for row in &window.rows {
        for column in col_start..=col_end {
            let value = row.get(column - 1).map(String::as_str).unwrap_or("");
            if !value.trim().is_empty() {
                non_empty += 1;
            }
            if let Ok(number) = value.trim().replace(',', "").parse::<f64>() {
                if number.is_finite() {
                    numbers.push(number);
                }
            }
        }
    }
    let value = match range.function.as_str() {
        "sum" => numbers.iter().sum::<f64>(),
        "count" => numbers.len() as f64,
        "counta" => non_empty as f64,
        "min" => numbers
            .iter()
            .copied()
            .reduce(f64::min)
            .ok_or_else(|| format!("{} has no numeric values in that range", range.function))?,
        "max" => numbers
            .iter()
            .copied()
            .reduce(f64::max)
            .ok_or_else(|| format!("{} has no numeric values in that range", range.function))?,
        _ => {
            if numbers.is_empty() {
                return Err("average needs at least one numeric value".to_string());
            }
            numbers.iter().sum::<f64>() / numbers.len() as f64
        }
    };
    Ok(render_number(value))
}

fn eval_a1_cell(
    sheet: &csvx_core::sheet::Sheet,
    columns: &[String],
    total: u64,
    cell: &A1Cell,
) -> Result<String, String> {
    if cell.column == 0 || cell.column > columns.len() {
        return Err(format!(
            "column {} is outside A..{} ({} columns)",
            cell.column,
            column_letters(columns.len()),
            columns.len()
        ));
    }
    if cell.row > total {
        return Err(format!("row {} is outside 1..={total}", cell.row));
    }
    let window = sheet.window(cell.row - 1, 1).map_err(|e| e.to_string())?;
    Ok(window
        .rows
        .first()
        .and_then(|row| row.get(cell.column - 1))
        .cloned()
        .unwrap_or_default())
}

fn column_letters(count: usize) -> String {
    if count == 0 {
        return String::new();
    }
    let mut value = count;
    let mut out = String::new();
    while value > 0 {
        let rem = ((value - 1) % 26) as u8;
        out.insert(0, (b'A' + rem) as char);
        value = (value - 1) / 26;
    }
    out
}

fn render_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 9e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

fn stats(stream: &mut TcpStream, root: &Path, params: &HashMap<String, String>) -> io::Result<()> {
    let (path, _rel) = match resolve_reason(root, params) {
        Ok(v) => v,
        Err(reason) => return bad_path_reason(stream, reason),
    };
    let sample: usize = params
        .get("sample")
        .and_then(|v| v.parse().ok())
        .unwrap_or(50_000)
        .min(MAX_SAMPLE);
    let (tx, rx) = std::sync::mpsc::channel::<ProgressEvent>();
    drop(rx);
    // `apply-edits=1` profiles the edited sheet; the temp file lives until the answer is built.
    let materialised = if params
        .get("apply-edits")
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false)
        || csvx_core::sheet::has_edits(&path)
    {
        let read = csvx_core::sheet::ReadOptions {
            delimiter: delimiter(params),
        };
        match csvx_core::sheet::materialize(&path, &read, &tx) {
            Ok(m) => Some(m),
            Err(e) => {
                return respond_json(
                    stream,
                    422,
                    &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
                )
            }
        }
    } else {
        None
    };
    let source: std::path::PathBuf = materialised
        .as_ref()
        .map(|m| m.path().to_path_buf())
        .unwrap_or_else(|| path.clone());
    match compute_column_stats(&source, delimiter(params), sample, 100_000, &tx) {
        Ok(cols) => {
            let items: Vec<String> = cols
                .iter()
                .map(|c| {
                    let top: Vec<String> = c
                        .top_values
                        .iter()
                        .take(10)
                        .map(|(v, n)| format!("[{},{}]", json_str(v), n))
                        .collect();
                    let numeric = if c.numeric_count == 0 {
                        "null".to_string()
                    } else {
                        format!(
                            r#"{{"count":{},"sum":{},"mean":{}}}"#,
                            c.numeric_count, c.numeric_sum, c.numeric_mean
                        )
                    };
                    format!(
                        r#"{{"name":{},"unique":{},"empty":{},"sampled":{},"numeric":{numeric},"top":[{}]}}"#,
                        json_str(&c.name),
                        c.unique_count,
                        c.empty_count,
                        c.total_sampled,
                        top.join(",")
                    )
                })
                .collect();
            respond_json(
                stream,
                200,
                &format!(r#"{{"columns":[{}]}}"#, items.join(",")),
            )
        }
        Err(e) => respond_json(
            stream,
            422,
            &format!(r#"{{"error":{}}}"#, json_str(&io_error_text(&e))),
        ),
    }
}

fn delimiter(params: &HashMap<String, String>) -> Delimiter {
    match params.get("delim").map(String::as_str) {
        Some("tab") | Some("\\t") => Delimiter::Tab,
        Some("semicolon") | Some(";") => Delimiter::Semicolon,
        Some("pipe") | Some("|") => Delimiter::Pipe,
        _ => Delimiter::Comma,
    }
}

/// Resolve `?path=` against the root and refuse anything that escapes it.
fn resolve(root: &Path, params: &HashMap<String, String>) -> Option<(PathBuf, String)> {
    let rel = params
        .get("path")?
        .trim_start_matches(['/', '\\'])
        .to_string();
    if rel.is_empty() {
        return None;
    }
    let candidate = root.join(&rel);
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return None;
    }
    Some((canonical, rel))
}

fn parse_query(q: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        out.insert(percent_decode(k), percent_decode(v));
    }
    out
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// HTTP 响应里的 io 错误：**中文句 + 括号里的机器码**，不把裸 errno 直接交给前端。
///
/// 12-17 实测：`/sheet?path=locked.csv` → `{"error":"Permission denied (os error 13)"}`，
/// 前端会原样显示。这里按 kind 收成固定句子，让同一原因在不同路由上说出同一句。
fn io_error_text(e: &std::io::Error) -> String {
    // **只翻译操作系统错误**（有 raw_os_error 的）：这类给人看的是 `Permission denied (os error 13)`。
    // 其余 io::Error（SQL 引擎、解析器包出来的）带着真正的诊断原因，原样保留——把它们也换成
    // 「读写失败」会丢掉「错在哪」，12-17 实测：分组上限和 SQL 语法错误就是这样被吞掉的。
    match e.raw_os_error() {
        Some(13) => "没有权限读取这个文件（错误码 13）".to_string(),
        Some(2) => "找不到这个文件（错误码 2）".to_string(),
        Some(21) => "这是一个目录，不是文件".to_string(),
        Some(code) => format!("读写失败（错误码 {code}）"),
        None => e.to_string(),
    }
}

pub(crate) fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The built-in viewer: one file, no build step, no dependencies.
///
/// It exists so "the backend is done" is something you can *look at*: it calls
/// only the public endpoints, so anything it can do, a real front-end can too.
const VIEWER_HTML: &str = include_str!("web/index.html");

/// Parse an optional numeric parameter, refusing garbage instead of ignoring it.
///
/// `?count=abc` silently becoming the default is how a caller ends up paging with
/// the wrong window and blaming the data.
fn number_param(
    stream: &mut TcpStream,
    params: &HashMap<String, String>,
    name: &str,
    default: u64,
) -> io::Result<Option<u64>> {
    match params.get(name) {
        None => Ok(Some(default)),
        Some(raw) => match raw.parse::<u64>() {
            Ok(value) => Ok(Some(value)),
            Err(_) => {
                bad_request(
                    stream,
                    &format!("{name} must be a number"),
                    name,
                    &format!("pass {name}=<non-negative integer>"),
                )?;
                Ok(None)
            }
        },
    }
}

/// A 400 with a machine-readable reason.
///
/// Every client-side mistake gets the same shape:
/// `{"error":"<sentence>","parameter":"<name>","hint":"<what to pass>"}`.
/// A front-end can point at the offending input instead of showing a wall of
/// text, and a test can assert on `parameter` rather than on wording.
fn bad_request(stream: &mut TcpStream, error: &str, parameter: &str, hint: &str) -> io::Result<()> {
    respond_json(
        stream,
        400,
        &format!(
            r#"{{"error":{},"parameter":{},"hint":{}}}"#,
            json_str(error),
            json_str(parameter),
            json_str(hint)
        ),
    )
}

/// Why a `path` did not resolve: missing, not found, or outside the root.
///
/// Three different mistakes deserve three different sentences — "outside root" for a
/// typo'd filename sends people looking for a sandbox problem that does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathError {
    Missing,
    NotFound,
    OutsideRoot,
    NotAFile,
}

impl PathError {
    fn message(self) -> &'static str {
        match self {
            Self::Missing => "没有给 path 参数",
            Self::NotFound => "找不到这个文件",
            Self::OutsideRoot => "这个路径在服务的目录之外",
            Self::NotAFile => "这是一个目录，不是文件",
        }
    }
}

fn resolve_reason(
    root: &Path,
    params: &HashMap<String, String>,
) -> Result<(PathBuf, String), PathError> {
    let rel = params
        .get("path")
        .map(|p| p.trim_start_matches(['/', '\\']).to_string())
        .ok_or(PathError::Missing)?;
    if rel.is_empty() {
        return Err(PathError::Missing);
    }
    let candidate = root.join(&rel);
    let canonical = candidate.canonicalize().map_err(|_| PathError::NotFound)?;
    if !canonical.starts_with(root) {
        return Err(PathError::OutsideRoot);
    }
    if !canonical.is_file() {
        return Err(PathError::NotAFile);
    }
    Ok((canonical, rel))
}

fn bad_path_reason(stream: &mut TcpStream, reason: PathError) -> io::Result<()> {
    bad_request(
        stream,
        reason.message(),
        "path",
        "path 用「目录内的相对路径」",
    )
}

/// `path` missing, or pointing outside `--root`.
fn bad_path(stream: &mut TcpStream) -> io::Result<()> {
    bad_request(
        stream,
        "没有给 path，或者它不在服务的目录里",
        "path",
        "path 用「目录内的相对路径」",
    )
}

fn bad_out(stream: &mut TcpStream) -> io::Result<()> {
    bad_request(
        stream,
        "out must stay inside root",
        "out",
        "pass out=<relative path inside the served directory>",
    )
}

fn respond_html(stream: &mut TcpStream, status: u16, body: &str) -> io::Result<()> {
    let request = http_ctx::current();
    let elapsed_ms = request.started.elapsed().as_secs_f64() * 1000.0;
    metrics::shared().record(&request.route, status, elapsed_ms);
    let reason = reason_for(status);
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         X-Response-Time: {elapsed_ms:.1}ms\r\n\
         {}Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n{}",
        body.len(),
        cors_headers(),
        if request.head_only { "" } else { body }
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn respond_bytes(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    disposition: &str,
    body: &[u8],
) -> io::Result<()> {
    let reason = reason_for(status);
    let request = http_ctx::current();
    let elapsed_ms = request.started.elapsed().as_secs_f64() * 1000.0;
    metrics::shared().record(&request.route, status, elapsed_ms);
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         X-Response-Time: {elapsed_ms:.1}ms\r\n\
         Content-Type: {content_type}\r\n\
         Content-Disposition: {disposition}\r\n\
         Content-Length: {}\r\n\
         {}Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        body.len(),
        cors_headers()
    );
    stream.write_all(head.as_bytes())?;
    if !request.head_only {
        stream.write_all(body)?;
    }
    stream.flush()
}

/// What a client needs to know after a 504: the engine stopped, the connection closed, and
/// retrying a smaller query is therefore safe. Both timeout sites say exactly this.
const TIMEOUT_ERROR: &str = "the query was interrupted";
const TIMEOUT_HINT: &str =
    "narrow the filter or page without one, or add LIMIT: the engine was stopped at the time \
     limit and the connection closed, so nothing keeps running and retrying with a smaller \
     scope is safe";

/// Opt-in strict parameter checking: `CSVX_STRICT_PARAMS=1`.
fn strict_params() -> bool {
    // On by default: a parameter nobody reads is a request the server silently ignored, and
    // the caller cannot tell. `CSVX_STRICT_PARAMS=0` turns the check off for a client
    // that appends its own extras (cache busters, proxies).
    match std::env::var("CSVX_STRICT_PARAMS") {
        Ok(v) => v != "0" && v != "false",
        Err(_) => true,
    }
}

/// The first request parameter that `/spec` does not list for this route, if any.
///
/// Routes with no declaration (static files, the viewer) are left alone: they take nothing,
/// and inventing an error there would break plain page requests.
fn unknown_parameter(path: &str, params: &HashMap<String, String>) -> Option<String> {
    let (_, allowed) = SPEC_PARAMS.iter().find(|(route, _)| *route == path)?;
    if allowed.is_empty() {
        return None;
    }
    params
        .keys()
        .find(|key| !allowed.iter().any(|a| a == key))
        .cloned()
}

/// What each status means for a caller, in one place.
///
/// `/spec` used to advertise six of them while the server returned sixteen, so a client
/// reading the contract could not know what 201, 202, 206, 304, 414, 416, 429, 500 or 503
/// meant. A test asserts every code `reason_for` knows has a note here.
const STATUS_NOTES: &[(u16, &str)] = &[
    (200, "here is what you asked for"),
    (
        201,
        "something was created; read the response body for where",
    ),
    (202, "a job was accepted; poll /job?id= for progress"),
    (204, "done, and there is deliberately nothing to read"),
    (206, "a byte range was served; more may follow"),
    (
        304,
        "nothing changed since your ETag; use the copy you have",
    ),
    (400, "your request is wrong (path, column, SQL, parameter)"),
    (404, "the target is not there"),
    (405, "wrong method for this route"),
    (
        409,
        "a compare-and-set lost; the body carries actual and expected",
    ),
    (414, "the request line is too long for this server"),
    (416, "the byte range does not fit the file"),
    (422, "this file cannot be read (encoding, header, shape)"),
    (429, "too many requests in flight; retry after a moment"),
    (
        500,
        "the server failed while answering; the log has the detail",
    ),
    (503, "the server is shutting down or not ready; retry later"),
    (504, "the engine was interrupted after the query budget"),
];

fn status_notes_json() -> String {
    STATUS_NOTES
        .iter()
        .map(|(code, note)| format!("\"{code}\":{}", json_str(note)))
        .collect::<Vec<_>>()
        .join(",")
}

fn reason_for(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        // 202 is what every job submission answers, and "Internal Server Error" next to a
        // successful 202 reads like a failure in every curl -i and in every proxy log.
        202 => "Accepted",
        204 => "No Content",
        206 => "Partial Content",
        304 => "Not Modified",
        416 => "Range Not Satisfiable",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        414 => "URI Too Long",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Internal Server Error",
    }
}

fn respond_json(stream: &mut TcpStream, status: u16, body: &str) -> io::Result<()> {
    respond(stream, status, body)
}

/// Process-wide request accounting, so an operator can answer "what is slow" without a
/// profiler attached.
///
/// It is a global rather than a threaded parameter because every response goes through
/// one place already (`respond`); adding an argument to forty handlers to record a
/// millisecond would be the sixth time this phase duplicated a rule to avoid one shared
/// object.
mod metrics {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;

    /// Latency bucket upper bounds, in milliseconds; the last one is open-ended.
    const BUCKETS: [u64; 13] = [
        1, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000, 30000,
    ];

    #[derive(Clone, Default)]
    struct RouteStat {
        count: u64,
        total_ms: f64,
        max_ms: f64,
        /// Same bucket layout as the global latency histogram, one per route: avg alone
        /// hides a route that is fast most of the time and pathological at p95.
        buckets: [u64; BUCKETS.len() + 1],
        errors: u64,
        /// Errors by code *for this route*. The global map answers "how many 404s", this
        /// answers "which route is returning them".
        status: std::collections::BTreeMap<u16, u64>,
    }

    pub struct Metrics {
        started: Instant,
        requests: AtomicU64,
        slow: AtomicU64,
        errors_4xx: AtomicU64,
        errors_5xx: AtomicU64,
        by_status: Mutex<BTreeMap<u16, u64>>,
        by_route: Mutex<BTreeMap<String, RouteStat>>,
        buckets: Mutex<[u64; BUCKETS.len() + 1]>,
        /// Which engine actually ran an analysis, counted where it is resolved. Without
        /// this, "is the SQL path being used at all" is a question answered by guessing.
        engines: Mutex<BTreeMap<String, u64>>,
        /// Journal records that could not be read, summed across requests. A count that only
        /// lived in one response would never reach a dashboard.
        journal_damaged: AtomicU64,
        /// The most recent file whose journal was damaged. A per-file map would grow with
        /// every path a client touches; one name is bounded and still actionable.
        last_damaged: Mutex<Option<String>>,
    }

    impl RouteStat {
        /// Upper bound of the bucket the target rank falls in, same approximation the
        /// global histogram uses (see `Metrics::percentile`).
        fn percentile(&self, quota: f64) -> u64 {
            let total: u64 = self.buckets.iter().sum();
            if total == 0 {
                return 0;
            }
            let target = (total as f64 * quota).ceil() as u64;
            let mut seen = 0u64;
            for (slot, count) in self.buckets.iter().enumerate() {
                seen += count;
                if seen >= target {
                    return BUCKETS.get(slot).copied().unwrap_or(30_000);
                }
            }
            30_000
        }
    }

    impl Metrics {
        fn new() -> Self {
            Self {
                started: Instant::now(),
                requests: AtomicU64::new(0),
                slow: AtomicU64::new(0),
                errors_4xx: AtomicU64::new(0),
                errors_5xx: AtomicU64::new(0),
                by_status: Mutex::new(BTreeMap::new()),
                by_route: Mutex::new(BTreeMap::new()),
                buckets: Mutex::new([0; BUCKETS.len() + 1]),
                engines: Mutex::new(BTreeMap::new()),
                journal_damaged: AtomicU64::new(0),
                last_damaged: Mutex::new(None),
            }
        }

        /// Note that `count` journal records could not be read.
        pub fn record_journal_damage(&self, count: usize, file: &std::path::Path) {
            if count == 0 {
                return;
            }
            self.journal_damaged
                .fetch_add(count as u64, Ordering::Relaxed);
            if let Ok(mut slot) = self.last_damaged.lock() {
                *slot = Some(file.to_string_lossy().to_string());
            }
        }

        /// Count one resolved engine, e.g. "native" or "sql".
        pub fn record_engine(&self, engine: &str) {
            if let Ok(mut map) = self.engines.lock() {
                *map.entry(engine.to_string()).or_insert(0) += 1;
            }
        }

        pub fn record(&self, route: &str, status: u16, elapsed_ms: f64) {
            self.requests.fetch_add(1, Ordering::Relaxed);
            if (400..500).contains(&status) {
                self.errors_4xx.fetch_add(1, Ordering::Relaxed);
            }
            if status >= 500 {
                self.errors_5xx.fetch_add(1, Ordering::Relaxed);
            }
            if elapsed_ms >= 1000.0 {
                self.slow.fetch_add(1, Ordering::Relaxed);
            }
            if let Ok(mut map) = self.by_status.lock() {
                *map.entry(status).or_insert(0) += 1;
            }
            if let Ok(mut map) = self.by_route.lock() {
                let entry = map.entry(route.to_string()).or_default();
                entry.count += 1;
                entry.total_ms += elapsed_ms;
                entry.max_ms = entry.max_ms.max(elapsed_ms);
                if status >= 400 {
                    entry.errors += 1;
                }
                *entry.status.entry(status).or_insert(0) += 1;
                let slot = BUCKETS
                    .iter()
                    .position(|upper| elapsed_ms <= *upper as f64)
                    .unwrap_or(BUCKETS.len());
                entry.buckets[slot] += 1;
            }
            if let Ok(mut buckets) = self.buckets.lock() {
                let slot = BUCKETS
                    .iter()
                    .position(|upper| elapsed_ms <= *upper as f64)
                    .unwrap_or(BUCKETS.len());
                buckets[slot] += 1;
            }
        }

        /// Approximate percentile from the bucket counts: the upper bound of the bucket
        /// the target rank falls in. Approximate on purpose — the alternative is storing
        /// every sample forever in a server that is meant to run unattended.
        fn percentile(&self, quota: f64) -> u64 {
            let Ok(buckets) = self.buckets.lock() else {
                return 0;
            };
            let total: u64 = buckets.iter().sum();
            if total == 0 {
                return 0;
            }
            let target = (total as f64 * quota).ceil() as u64;
            let mut seen = 0u64;
            for (slot, count) in buckets.iter().enumerate() {
                seen += count;
                if seen >= target {
                    return BUCKETS
                        .get(slot)
                        .copied()
                        .unwrap_or(BUCKETS[BUCKETS.len() - 1]);
                }
            }
            BUCKETS[BUCKETS.len() - 1]
        }

        pub fn to_json(&self, jobs: (usize, usize)) -> String {
            let uptime = self.started.elapsed().as_secs();
            let status = match self.by_status.lock() {
                Ok(map) => map
                    .iter()
                    .map(|(code, count)| format!("\"{code}\":{count}"))
                    .collect::<Vec<_>>()
                    .join(","),
                Err(_) => String::new(),
            };
            let routes = match self.by_route.lock() {
                Ok(map) => map
                    .iter()
                    .map(|(route, stat)| {
                        let by_status = stat
                            .status
                            .iter()
                            .map(|(code, count)| format!("\"{code}\":{count}"))
                            .collect::<Vec<_>>()
                            .join(",");
                        format!(
                            "{}:{{\"count\":{},\"avgMs\":{:.1},\"p50Ms\":{},\"p95Ms\":{},\"maxMs\":{:.1},\"errors\":{},\"status\":{{{by_status}}}}}",
                            super::json_str(route),
                            stat.count,
                            if stat.count > 0 {
                                stat.total_ms / stat.count as f64
                            } else {
                                0.0
                            },
                            stat.percentile(0.50),
                            stat.percentile(0.95),
                            stat.max_ms,
                            stat.errors
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(","),
                Err(_) => String::new(),
            };
            let buckets = match self.buckets.lock() {
                Ok(values) => values
                    .iter()
                    .enumerate()
                    .map(|(slot, count)| {
                        let label = BUCKETS
                            .get(slot)
                            .map(|b| format!("<={b}ms"))
                            .unwrap_or(">30000ms".to_string());
                        format!("{}:{count}", super::json_str(&label))
                    })
                    .collect::<Vec<_>>()
                    .join(","),
                Err(_) => String::new(),
            };
            let engines = match self.engines.lock() {
                Ok(map) => map
                    .iter()
                    .map(|(name, count)| format!("{}:{count}", super::json_str(name)))
                    .collect::<Vec<_>>()
                    .join(","),
                Err(_) => String::new(),
            };
            format!(
                r#"{{"uptimeSeconds":{uptime},"requests":{},"errors4xx":{},"errors5xx":{},"slowRequests":{},"p50Ms":{},"p95Ms":{},"status":{{{status}}},"routes":{{{routes}}},"latencyBuckets":{{{buckets}}},"jobs":{{"total":{},"running":{}}},"engines":{{{}}},"journalDamaged":{},"lastDamagedFile":{}}}"#,
                self.requests.load(Ordering::Relaxed),
                self.errors_4xx.load(Ordering::Relaxed),
                self.errors_5xx.load(Ordering::Relaxed),
                self.slow.load(Ordering::Relaxed),
                self.percentile(0.50),
                self.percentile(0.95),
                jobs.0,
                jobs.1,
                engines,
                self.journal_damaged.load(Ordering::Relaxed),
                match self.last_damaged.lock() {
                    Ok(slot) => match slot.as_deref() {
                        Some(p) => super::json_str(p),
                        None => "null".to_string(),
                    },
                    Err(_) => "null".to_string(),
                }
            )
        }
    }

    pub fn shared() -> &'static Metrics {
        static METRICS: OnceLock<Metrics> = OnceLock::new();
        METRICS.get_or_init(Metrics::new)
    }
}

/// What the current connection asked for that every response must honour.
///
/// Handlers take `&mut TcpStream` and nothing else, and threading a context through
/// forty of them would be churn; each connection is its own thread, so a thread-local is
/// exactly the right scope. It is set in `handle` and read by the two response helpers —
/// one place to add "the browser needs this header".
mod http_ctx {
    use std::cell::RefCell;

    #[derive(Clone)]
    pub struct Request {
        /// `HEAD`: send the headers a `GET` would, and no body.
        pub head_only: bool,
        /// `If-None-Match`: the validator the client already has.
        pub if_none_match: Option<String>,
        /// `METHOD /route`, for the metrics table.
        pub route: String,
        /// When this request started, for `X-Response-Time`.
        pub started: std::time::Instant,
        /// `Accept-Encoding` mentions gzip, so a large body may be compressed.
        pub accept_gzip: bool,
        /// `Range: bytes=start-end`, already parsed into numbers.
        pub range: Option<(u64, Option<u64>)>,
        /// The address this request arrived on, so a served page can be told which server is serving it.
        pub local: Option<std::net::SocketAddr>,
    }

    impl Default for Request {
        fn default() -> Self {
            Self {
                head_only: false,
                if_none_match: None,
                route: String::new(),
                started: std::time::Instant::now(),
                accept_gzip: false,
                range: None,
                local: None,
            }
        }
    }

    thread_local! {
        static CURRENT: RefCell<Request> = RefCell::new(Request::default());
    }

    pub fn set(request: Request) {
        CURRENT.with(|c| *c.borrow_mut() = request);
    }

    pub fn current() -> Request {
        CURRENT.with(|c| c.borrow().clone())
    }

    /// The address of the listening socket for the request in flight.
    pub fn current_local_addr() -> Option<std::net::SocketAddr> {
        CURRENT.with(|c| c.borrow().local)
    }
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) -> io::Result<()> {
    let request = http_ctx::current();
    let elapsed_ms = request.started.elapsed().as_secs_f64() * 1000.0;
    metrics::shared().record(&request.route, status, elapsed_ms);
    let timing = format!("X-Response-Time: {elapsed_ms:.1}ms\r\n");

    // A 782-column window is 3.6 KB per row; gzip is the difference between a page that
    // loads and one that does not. Compress first, because a compressed body is a
    // different representation and therefore carries a different validator.
    let payload: std::borrow::Cow<'_, [u8]> = if request.accept_gzip && body.len() > 512 {
        match gzip(body.as_bytes()) {
            Some(compressed) => std::borrow::Cow::Owned(compressed),
            None => std::borrow::Cow::Borrowed(body.as_bytes()),
        }
    } else {
        std::borrow::Cow::Borrowed(body.as_bytes())
    };
    let compressed = payload.len() < body.len();
    let etag = if compressed {
        format!("\"fnv-{:016x}-gz\"", fnv1a(body.as_bytes()))
    } else {
        format!("\"fnv-{:016x}\"", fnv1a(body.as_bytes()))
    };
    // Only a successful body is worth revalidating; a preflight or an error is not.
    let taggable = status == 200;
    if taggable && request.if_none_match.as_deref() == Some(etag.as_str()) {
        let head = format!(
            "HTTP/1.1 304 Not Modified\r\n\
             ETag: {etag}\r\n\
             Content-Length: 0\r\n\
             {timing}\
             {}Connection: close\r\n\r\n",
            cors_headers()
        );
        stream.write_all(head.as_bytes())?;
        return stream.flush();
    }
    // `cors_headers()` already exposes ETag and X-Response-Time for every response;
    // repeating it here would send the header twice on JSON answers.
    let extra = if taggable {
        format!("ETag: {etag}\r\n")
    } else {
        String::new()
    };
    let encoding = if compressed {
        "Content-Encoding: gzip\r\nVary: Accept-Encoding\r\n"
    } else {
        "Vary: Accept-Encoding\r\n"
    };
    let reason = reason_for(status);
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         {encoding}{extra}{timing}{}Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        payload.len(),
        cors_headers()
    );
    stream.write_all(response.as_bytes())?;
    if !request.head_only {
        stream.write_all(&payload)?;
    }
    stream.flush()
}

/// Gzip a JSON body, or `None` when compression would not help.
fn gzip(bytes: &[u8]) -> Option<Vec<u8>> {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    let mut encoder = GzEncoder::new(Vec::with_capacity(bytes.len() / 4), Compression::fast());
    std::io::Write::write_all(&mut encoder, bytes).ok()?;
    encoder.finish().ok()
}

/// The CORS answer, in one place: browsers need `POST`, `HEAD` and the preflight.
fn cors_headers() -> String {
    // The frontend runs on another port, so every response is cross-origin. Without
    // `Expose-Headers` the browser hides all but a handful of headers from JavaScript:
    // the download then cannot report its size or resume, and the file name has to be
    // guessed — all of that fails silently, which is why it has to be spelled out here.
    "Access-Control-Allow-Origin: *\r\n\
     Access-Control-Allow-Methods: GET, POST, HEAD, OPTIONS\r\n\
     Access-Control-Allow-Headers: *\r\n\
     Access-Control-Expose-Headers: Content-Length, Content-Range, Content-Disposition, ETag, X-Response-Time\r\n\
     Access-Control-Max-Age: 600\r\n\
     Vary: Origin\r\n"
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_json_and_keeps_unicode() {
        assert_eq!(json_str("a\"b\\c\n中"), "\"a\\\"b\\\\c\\n中\"");
    }

    #[test]
    fn decodes_percent_encoding() {
        assert_eq!(percent_decode("a%20b%2Fc+d"), "a b/c d");
    }

    #[test]
    fn parses_query_string() {
        let q = parse_query("path=a.csv&start=10&count=5");
        assert_eq!(q.get("path").unwrap(), "a.csv");
        assert_eq!(q.get("start").unwrap(), "10");
    }

    #[test]
    fn refuses_paths_outside_root() {
        let root = std::env::temp_dir().join(format!("csvs_srv_root_{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("ok.csv"), "a\n1\n").unwrap();
        let root = root.canonicalize().unwrap();

        let mut p = HashMap::new();
        p.insert("path".to_string(), "../../etc/passwd".to_string());
        assert!(resolve(&root, &p).is_none());

        p.insert("path".to_string(), "ok.csv".to_string());
        assert!(resolve(&root, &p).is_some());

        std::fs::remove_dir_all(&root).ok();
    }
}

#[cfg(test)]
mod web_path_tests {
    use super::*;

    /// Path handling has to behave the same on every platform, because the request path always uses `/` while the filesystem does
    /// not. These assertions are cheap and run everywhere, so a Windows-only regression is caught before it reaches CI.
    #[test]
    fn a_request_path_cannot_escape_the_web_root() {
        let dir = std::env::temp_dir().join(format!("csvx-webpath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets")).expect("dir");
        std::fs::write(dir.join("index.html"), "<html></html>").expect("index");
        std::fs::write(dir.join("assets/app.js"), "x").expect("asset");
        std::fs::write(dir.join("secret.txt"), "no").expect("secret");
        // The static lives for the whole process; a second test using it would see the same root, which is fine because the path
        // assertions below do not depend on which root is set.
        WEB_ROOT.set(dir.clone()).ok();

        assert_eq!(
            web_file("index.html").as_deref(),
            Some(b"<html></html>".as_slice())
        );
        assert_eq!(web_file("/assets/app.js").as_deref(), Some(b"x".as_slice()));
        // Climbing out, in both spellings: the browser sends `/`, a Windows test or a hand-written path may send `\`.
        assert!(web_file("assets/../secret.txt").is_none());
        assert!(web_file("assets\\..\\secret.txt").is_none());
        assert!(web_file("/etc/passwd").is_none());
        assert!(web_file("C:\\Windows\\win.ini").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn asset_types_cover_what_a_bundle_ships() {
        assert_eq!(
            asset_type("/assets/index-abc.js"),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            asset_type("/assets/index-abc.css"),
            "text/css; charset=utf-8"
        );
        assert_eq!(asset_type("/assets/logo.svg"), "image/svg+xml");
        assert_eq!(asset_type("/assets/font.woff2"), "font/woff2");
        assert_eq!(asset_type("/assets/data.bin"), "application/octet-stream");
    }
}
