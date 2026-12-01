//! Cleanup of materialized cache files: dead owners go immediately, over-age files
//! go whatever the probe could establish (a probe that cannot answer must never pin
//! a file on disk forever).

#[cfg(test)]
mod ttl_tests {
    use crate::cache::{cleanup_materialized_in, mcp_process_liveness, Liveness, MATERIALIZED_TTL};
    use std::path::Path;

    const TTL: std::time::Duration = MATERIALIZED_TTL;

    fn private_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("csvs_{tag}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn backdate(path: &Path, seconds: u64) {
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }

    #[test]
    fn startup_cleanup_removes_dead_materialized_files() {
        // A private directory keeps the assertion independent of whatever else is
        // in the shared temp dir (earlier runs used to leave artifacts behind).
        let dir = private_dir("startup");
        let dead = dir.join("csvx-materialized-4294967295-1.csv");
        let live = dir.join(format!("csvx-materialized-{}-test.csv", std::process::id()));
        std::fs::write(&dead, "x").unwrap();
        std::fs::write(&live, "x").unwrap();
        let removed = cleanup_materialized_in(&dir, TTL, mcp_liveness_for_tests);
        assert_eq!(removed, 1);
        assert!(!dead.exists());
        assert!(live.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    fn mcp_liveness_for_tests(pid: u32) -> Liveness {
        if pid == std::process::id() {
            Liveness::Alive
        } else if pid == 0 || pid > i32::MAX as u32 {
            Liveness::Dead
        } else if csvx_core::process::process_alive(pid) {
            Liveness::Alive
        } else {
            Liveness::Dead
        }
    }

    /// The regression this guards: a probe that cannot answer must not pin files
    /// forever. `Unknown` is treated like `Alive`, so the TTL has to reclaim them.
    #[test]
    fn ttl_reclaims_files_when_the_probe_is_unavailable() {
        let dir = private_dir("ttl");
        let unknown = dir.join("csvx-materialized-424242-1.csv");
        let alive = dir.join("csvx-materialized-424243-1.csv");
        let fresh = dir.join("csvx-materialized-424244-1.csv");
        for path in [&unknown, &alive, &fresh] {
            std::fs::write(path, "x").unwrap();
        }
        // Backdate two of them past the TTL, leave one fresh.
        for path in [&unknown, &alive] {
            backdate(path, 48 * 3600);
        }
        let probe = |pid: u32| {
            if pid == 424243 {
                Liveness::Alive
            } else if pid == 424242 {
                Liveness::Unknown
            } else {
                Liveness::Alive
            }
        };
        let removed = cleanup_materialized_in(&dir, TTL, probe);
        assert_eq!(removed, 2, "unknown and over-age files are both reclaimed");
        assert!(!unknown.exists(), "unknown liveness + TTL removes the file");
        assert!(
            !alive.exists(),
            "a live owner does not keep a file past the TTL"
        );
        assert!(fresh.exists(), "a fresh file of a live owner stays");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dead_owners_are_removed_without_waiting_for_the_ttl() {
        let dir = private_dir("dead");
        let dead = dir.join("csvx-materialized-424245-1.csv");
        std::fs::write(&dead, "x").unwrap();
        let removed = cleanup_materialized_in(&dir, TTL, |_| Liveness::Dead);
        assert_eq!(removed, 1);
        assert!(!dead.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The operator switch must behave exactly like an unavailable probe: nothing is
    /// removed before the TTL, everything is removed after it.
    #[test]
    fn the_probe_switch_forces_ttl_only_cleanup() {
        let dir = private_dir("probeoff");
        let fresh = dir.join("csvx-materialized-434343-1.csv");
        std::fs::write(&fresh, "x").unwrap();

        // SAFETY: this test is the only one that touches the variable, and it
        // restores it before returning.
        unsafe { std::env::set_var("CSVX_MCP_PROBE", "off") };
        assert_eq!(mcp_process_liveness(434343), Liveness::Unknown);
        let kept = cleanup_materialized_in(&dir, TTL, mcp_process_liveness);
        assert_eq!(kept, 0, "a fresh file survives a probe that cannot answer");
        assert!(fresh.exists());

        backdate(&fresh, 30 * 3600);
        let removed = cleanup_materialized_in(&dir, TTL, mcp_process_liveness);
        unsafe { std::env::remove_var("CSVX_MCP_PROBE") };
        assert_eq!(
            removed, 1,
            "the TTL reclaims it even with probing switched off"
        );
        assert!(!fresh.exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
