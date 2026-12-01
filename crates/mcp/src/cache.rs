use std::path::Path;

pub(crate) struct CachedMaterialized {
    pub(crate) key: String,
    pub(crate) path: std::path::PathBuf,
    pub(crate) size: u64,
}

const MATERIALIZE_CACHE_MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MATERIALIZE_CACHE_MAX_ENTRIES: usize = 16;

pub(crate) fn materialize_cache_limits() -> (u64, usize) {
    let bytes = std::env::var("CSVX_MCP_CACHE_BYTES")
        .ok()
        .and_then(|value| match value.parse::<u64>() {
            Ok(parsed) if parsed > 0 => Some(parsed),
            _ => {
                static WARNED: std::sync::Once = std::sync::Once::new();
                WARNED.call_once(|| {
                    eprintln!(
                        "warning: CSVX_MCP_CACHE_BYTES={value:?} is invalid; using default {}",
                        MATERIALIZE_CACHE_MAX_BYTES
                    );
                });
                None
            }
        });
    let entries = std::env::var("CSVX_MCP_CACHE_ENTRIES")
        .ok()
        .and_then(|value| match value.parse::<usize>() {
            Ok(parsed) if parsed > 0 => Some(parsed),
            _ => {
                static WARNED: std::sync::Once = std::sync::Once::new();
                WARNED.call_once(|| {
                    eprintln!(
                        "warning: CSVX_MCP_CACHE_ENTRIES={value:?} is invalid; using default {}",
                        MATERIALIZE_CACHE_MAX_ENTRIES
                    );
                });
                None
            }
        });
    (
        bytes.unwrap_or(MATERIALIZE_CACHE_MAX_BYTES),
        entries.unwrap_or(MATERIALIZE_CACHE_MAX_ENTRIES),
    )
}

pub(crate) fn cache_lookup(
    entries: &mut Vec<CachedMaterialized>,
    key: &str,
) -> Option<std::path::PathBuf> {
    let position = entries.iter().position(|entry| entry.key == key)?;
    let entry = entries.remove(position);
    if !entry.path.exists() {
        return None;
    }
    let path = entry.path.clone();
    entries.push(entry);
    Some(path)
}

pub(crate) fn cache_insert(
    entries: &mut Vec<CachedMaterialized>,
    entry: CachedMaterialized,
    max_bytes: u64,
    max_entries: usize,
) {
    let mut total: u64 = entries.iter().map(|entry| entry.size).sum();
    while !entries.is_empty()
        && (entries.len() >= max_entries || total.saturating_add(entry.size) > max_bytes)
    {
        let evicted = entries.remove(0);
        total = total.saturating_sub(evicted.size);
        let _ = std::fs::remove_file(evicted.path);
    }
    entries.push(entry);
}

pub(crate) static MATERIALIZE_CACHE: std::sync::OnceLock<
    std::sync::Mutex<Vec<CachedMaterialized>>,
> = std::sync::OnceLock::new();

/// Materialized files older than this are removed whether or not their owner is
/// still running: a probe that cannot answer must never pin a file on disk forever.
pub(crate) const MATERIALIZED_TTL: std::time::Duration =
    std::time::Duration::from_secs(24 * 60 * 60);

/// What the liveness probe could establish. `Unknown` (no `ps`, no permission,
/// unparseable PID) is a third answer, never silently read as "alive".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Liveness {
    Alive,
    Dead,
    Unknown,
}

pub(crate) fn mcp_process_liveness(pid: u32) -> Liveness {
    // `CSVX_MCP_PROBE=off` is the operator switch for "never ask the OS": the TTL
    // alone then decides, which is exactly the behaviour a locked-down host needs.
    if std::env::var("CSVX_MCP_PROBE").is_ok_and(|value| value == "off") {
        return Liveness::Unknown;
    }
    if pid == std::process::id() {
        return Liveness::Alive;
    }
    // A PID outside the signed range cannot name a process, so it is dead, not
    // unknown — the TTL is for files whose owner we cannot judge, not for these.
    if pid == 0 || pid > i32::MAX as u32 {
        return Liveness::Dead;
    }
    if csvx_core::process::process_alive(pid) {
        Liveness::Alive
    } else {
        Liveness::Dead
    }
}

pub(crate) fn cleanup_stale_mcp_materialized() -> usize {
    cleanup_materialized_in(
        &std::env::temp_dir(),
        MATERIALIZED_TTL,
        mcp_process_liveness,
    )
}

/// Remove `csvx-materialized-<pid>-*` files that are dead or older than `ttl`.
///
/// A live owner keeps its fresh files; `Liveness::Unknown` behaves exactly like
/// `Alive` for idempotence, so only the TTL can reclaim the file — that is the
/// path that still works where an external probe is unavailable by design.
pub(crate) fn cleanup_materialized_in(
    dir: &Path,
    ttl: std::time::Duration,
    probe: impl Fn(u32) -> Liveness,
) -> usize {
    let mut removed = 0usize;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return removed;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(rest) = name.strip_prefix("csvx-materialized-") else {
            continue;
        };
        let Some(pid) = rest
            .split('-')
            .next()
            .and_then(|value| value.parse::<u32>().ok())
        else {
            continue;
        };
        let stale = match probe(pid) {
            Liveness::Dead => true,
            Liveness::Alive | Liveness::Unknown => entry
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age >= ttl),
        };
        if stale && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub(crate) static MATERIALIZE_HITS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static MATERIALIZE_MISSES: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub(crate) fn mcp_materialize(input: &Path) -> Result<std::path::PathBuf, String> {
    if !csvx_core::encoding::is_compressed(input) {
        return Ok(input.to_path_buf());
    }
    let metadata = std::fs::metadata(input).map_err(|error| error.to_string())?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::MetadataExt;
        format!(
            "{}:{}",
            metadata.ino(),
            metadata.ctime_nsec() + metadata.ctime() * 1_000_000_000
        )
    };
    #[cfg(not(unix))]
    let identity = "0".to_string();
    let key = format!(
        "{}:{}:{}:{}",
        input
            .canonicalize()
            .unwrap_or_else(|_| input.to_path_buf())
            .display(),
        metadata.len(),
        modified,
        identity
    );
    let cache = MATERIALIZE_CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    if let Ok(mut entries) = cache.lock() {
        if let Some(path) = cache_lookup(&mut entries, &key) {
            MATERIALIZE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Ok(path);
        }
    }
    MATERIALIZE_MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let stamp = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    );
    let path = std::env::temp_dir().join(format!("csvx-materialized-{stamp}.csv"));
    let mut reader = csvx_core::encoding::open_decoded(input).map_err(|error| error.to_string())?;
    let mut writer = std::fs::File::create(&path).map_err(|error| error.to_string())?;
    std::io::copy(&mut reader, &mut writer).map_err(|error| error.to_string())?;
    let size = std::fs::metadata(&path)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    let (max_bytes, max_entries) = materialize_cache_limits();
    if let Ok(mut entries) = cache.lock() {
        cache_insert(
            &mut entries,
            CachedMaterialized {
                key,
                path: path.clone(),
                size,
            },
            max_bytes,
            max_entries,
        );
    }
    Ok(path)
}

#[cfg(test)]
pub(crate) fn cleanup_mcp_materialized() {
    if let Some(cache) = MATERIALIZE_CACHE.get() {
        if let Ok(mut entries) = cache.lock() {
            for entry in entries.drain(..) {
                let _ = std::fs::remove_file(entry.path);
            }
        }
    }
}
