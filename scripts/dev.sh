#!/usr/bin/env bash
# Feedback loop sized to the task, because a 2-minute command after every edit is
# how an evening disappears.
#
#   scripts/dev.sh check [crate]      ~3 s    types only, no linking, no test binaries
#   scripts/dev.sh test -p core --lib ~5 s   arguments go straight to cargo test
#   scripts/dev.sh gate               ~90 s  fmt + clippy + full workspace tests
#
# The rule: `check` while editing, `test` when a feature is complete, `gate` once
# per batch of commits — never after every keystroke.
set -euo pipefail
cd "$(dirname "$0")/.."

# A non-login shell does not have cargo on PATH; find it rather than assume.
if ! command -v cargo >/dev/null 2>&1; then
  for candidate in "$HOME/.cargo/bin" /usr/local/bin /opt/homebrew/bin; do
    if [ -x "$candidate/cargo" ]; then
      PATH="$candidate:$PATH"
      export PATH
      break
    fi
  done
fi
command -v cargo >/dev/null 2>&1 || {
  echo "cargo not found on PATH" >&2
  exit 2
}

crate() { echo "${1:-csvx-core}"; }

case "${1:-check}" in
  check)
    time cargo check -p "$(crate "${2:-}")" --all-targets
    ;;
  test)
    shift
    time cargo test --quiet "$@"
    ;;
  gate)
    # One gate at a time. Two runs in the same workspace collide on the e2e ports (4173/8808/9333) and on the visual stack, and the
    # symptom is not "port in use": a stage waits for a browser that another run is holding, which is how one run sat for 6778 seconds
    # with nothing to print. The lock names the owner so the second caller knows what to wait for.
    GATE_LOCK="${CSVX_GATE_LOCK:-${TMPDIR:-/tmp}/csvx-gate.lock}"
    if ! mkdir "$GATE_LOCK" 2>/dev/null; then
      owner="$(cat "$GATE_LOCK/pid" 2>/dev/null || echo unknown)"
      # A killed run leaves the lock behind; a stale lock must not block every later gate.
      if [ "$owner" != "unknown" ] && ! kill -0 "$owner" 2>/dev/null; then
        printf 'stale gate lock from pid %s (not running); taking it over\n' "$owner" >&2
        rm -rf "$GATE_LOCK"
        mkdir "$GATE_LOCK" 2>/dev/null || { printf 'could not take over %s\n' "$GATE_LOCK" >&2; exit 2; }
      else
        printf 'gate already running (pid %s, lock %s)\n' "$owner" "$GATE_LOCK" >&2
        printf 'wait for it, or remove the lock if that process is gone\n' >&2
        exit 2
      fi
    fi
    echo "$$" > "$GATE_LOCK/pid"
    trap 'rm -rf "$GATE_LOCK"' EXIT INT TERM
    # Every stage names itself when it starts and again when it ends. A gate that only
    # prints "passed" leaves the next person grepping logs to find out which of five
    # commands failed; the failing stage can say so itself.
    # Milliseconds without depending on GNU date: python3 is already required by
    # several stages, and it is the only portable clock on this machine.
    now_ms() { python3 -c 'import time; print(int(time.time() * 1000))'; }
    GATE_TIMES=()
    GATE_TIMES_FILE="$(mktemp -t csvx-gate-times)"
    # Outside the repo on purpose: the layout check guards the root, and a timing artifact
    # has no business in the tree.
    GATE_TIMES_JSON="${CSVX_GATE_TIMES_JSON:-${TMPDIR:-/tmp}/csvx-gate-times.json}"
    print_stage_times() {
      [ "${#GATE_TIMES[@]}" -gt 0 ] || return 0
      printf '== gate timings (slowest first) ==\n'
      printf '%s\n' "${GATE_TIMES[@]}" | sort -k2 -nr | awk '{ printf "   %7.2fs  %s\n", $2 / 1000, $1 }'
      # Hand the numbers to the comparison stage without making the tree dirty.
      printf '%s\n' "${GATE_TIMES[@]}" > "$GATE_TIMES_FILE"
      python3 - "$GATE_TIMES_FILE" "$GATE_TIMES_JSON" <<'PY_TIMES'
import json, pathlib, sys, time
rows = {}
for line in pathlib.Path(sys.argv[1]).read_text().splitlines():
    name, _, millis = line.rpartition(" ")
    if name:
        rows[name] = round(int(millis) / 1000, 2)
pathlib.Path(sys.argv[2]).write_text(
    json.dumps({"captured": time.strftime("%Y-%m-%d %H:%M"), "stages": rows}, ensure_ascii=False, indent=2) + "\n"
)
PY_TIMES
      rm -f "$GATE_TIMES_FILE"
    }
    # How many skip events exist right now. A stage that records one while it runs gets a
    # "skipped" line instead of "ok": exiting 0 is not the same as having measured.
    skip_count() { python3 scripts/lib/gate_skips.py count 2>/dev/null || echo 0; }
    run_stage() {
      local name="$1"
      shift
      printf '== %s ==\n' "$name"
      local started finished skips_before skips_after
      skips_before="$(skip_count)"
      started="$(now_ms)"
      if ! "$@"; then
        finished="$(now_ms)"
        GATE_TIMES+=("$name $((finished - started))")
        printf '== stage %s failed after %ss ==\n' "$name" "$(awk -v ms=$((finished - started)) 'BEGIN { printf "%.1f", ms / 1000 }')" >&2
        print_stage_times >&2
        return 1
      fi
      finished="$(now_ms)"
      GATE_TIMES+=("$name $((finished - started))")
      skips_after="$(skip_count)"
      if [ "$skips_after" -gt "$skips_before" ] 2>/dev/null; then
        printf '== %s skipped (%ss) ==\n' "$name" "$(awk -v ms=$((finished - started)) 'BEGIN { printf "%.1f", ms / 1000 }')"
      else
        printf '== %s ok (%ss) ==\n' "$name" "$(awk -v ms=$((finished - started)) 'BEGIN { printf "%.1f", ms / 1000 }')"
      fi
    }
    run_stage layout bash scripts/check_layout.sh
    # A generated checkpoint that nobody regenerated describes a project that no longer
    # exists: this stage compares it with progress.md and fails when it lags behind.
    run_stage relay-block python3 scripts/check_relay_block.py
    run_stage doc-steps python3 scripts/check_doc_steps.py
    run_stage batch-originals python3 scripts/check_batch_convert_originals.py
    run_stage deploy-doc bash scripts/check_deploy_doc.sh
    run_stage quickstart-doc bash scripts/check_quickstart_doc.sh
    run_stage workflow-paths python3 scripts/check_workflow_paths.py
    run_stage night-checkpoint python3 scripts/check_night_checkpoint.py
    # The trend verdict's thresholds were reasoned, not measured. Replaying the recorded history
    # checks the invariants a verdict must obey (no "ok" while over budget, no "worsening" without
    # a reason) and keeps the judgement deterministic.
    run_stage evidence-replay python3 scripts/replay_evidence_trend.py --quiet
    # The endpoint check probes a real serve, so it needs a binary. It used to assume one was
    # already built: on a fresh CI runner the stage failed in 0.3s with "no csvx binary", which
    # reads like a broken route rather than a missing build. Build first, explicitly.
    run_stage build cargo build -p csvx-cli
    # A renamed route breaks the app in a way that only shows up as a UI timeout; this
    # stage asks a real serve about every path the app and the harnesses use.
    run_stage endpoints python3 scripts/check_endpoints.py
    # A documented measurement that nobody re-runs becomes folklore: the `/sheet` probe latency
    # (7 ms indexed, 22 ms unindexed at 200k rows) is re-measured in every gate.
    run_stage probe-latency python3 scripts/check_probe_latency.py
    run_stage fmt cargo fmt --all -- --check
    # A deliberately failing stage, so the naming can be tested without breaking a build.
    if [ "${GATE_FAIL_TEST:-0}" = "1" ]; then
      run_stage selftest false || exit 1
    fi
    run_stage clippy-core \
      cargo clippy --workspace --all-targets --features sql -p csvx-core -- -D warnings
    run_stage clippy-cli \
      cargo clippy --workspace --all-targets -p csvx-cli -- -D warnings
    # The workspace suite runs the 168 HTTP tests; on a loaded machine it has flaked
    # once (the assertions were never weakened). Retry once, visibly, like CI does.
    # A hung stage must become a red with a reason, not an afternoon: this exact command once ran 6778 s with nothing to show.
    # `timeout` is GNU coreutils and macOS runners do not ship it, so prefer it and fall back to running the command directly —
    # a missing watchdog must not be the reason a gate cannot run.
    gate_timeout() {
      local limit="$1"
      shift
      if command -v timeout >/dev/null 2>&1; then timeout "$limit" "$@"; else "$@"; fi
    }
    if ! run_stage tests gate_timeout 900 cargo test --workspace --quiet; then
      printf '== warning: tests failed once; retrying (known load flake) ==\n' >&2
      run_stage tests-retry gate_timeout 900 cargo test --workspace --quiet || exit 1
    fi
    # `sql` is an optional feature of core, and the CLI turns it on. Testing the
    # workspace alone builds core *without* it, so core's own SQL tests — the read-only
    # guard, the query wrapper — used to be skipped by the gate entirely.
    run_stage tests-sql cargo test -p csvx-core --features sql --quiet
    # Export fidelity: a plain copy must stay byte-faithful, which a retyping engine
    # silently breaks ( `-12.50` → `-12.5` ). The check builds its own fixture, starts
    # a serve for the `/export` path and exits non-zero on any cell mismatch.
    run_stage export-fidelity python3 scripts/check_export_fidelity.py --http
    # The volume pack is where a silent regression is expensive (10 files must stay 10 files, and
    # the ZIP must not double). It builds its own 5M-row fixture, measures, and compares against
    # docs/VOLUME_BASELINE.json; `--self-test` runs the comparison logic without a build.
    run_stage volume-baseline python3 scripts/check_volume_baseline.py
    # Scroll latency on a 200k sheet: the benchmark existed but needed four manual steps, so nobody ran
    # it. The stage owns its serve/host/Chrome, records the median and compares on the same machine only.
    run_stage scroll-bench bash scripts/check_scroll_bench.sh
    # The five steps from docs/WORKFLOW_AUDIT.md, re-measured: open, filter, edit+undo, export, reload.
    # Each step has a budget of twice its recorded time, because "the fifth step got slower" is how a
    # product feels broken while every unit test stays green.
    run_stage workflow bash scripts/check_workflow_gate.sh
    # The backend's English refusals are inventoried and classified by hand; this fails when the source gains one
    # nobody classified, or keeps one the code no longer emits.
    run_stage refusals python3 scripts/check_refusals_sync.py
    # The five failure-message rules in docs/BUG_CLASSES.md: bare OS codes, unlisted English
    # sentences, and generic+enum swallowing are mechanical, so they are checked instead of remembered.
    run_stage message-rules python3 scripts/check_message_rules.py
    # A number that appears in three files is a copy waiting to go stale; each living number names
    # its one source (docs/COUNT_SOURCES.md) and the copies are compared in the gate.
    run_stage doc-counts python3 scripts/check_doc_counts.py
    # An E2E script nobody runs rots: check_pivotchart_e2e stayed broken for two rounds after a dialog rename. Every
    # browser script must be wired into a stage or carry a reason it cannot be.
    run_stage e2e-wiring python3 scripts/check_e2e_wiring.py
    # The two writers (goal session and the 2-hour automation) must never overlap; the
    # rule lives in a script so both ask the same question instead of trusting prose.
    # `--runs` lets a caller fold in the fallback's last result (exit 2 = needs a look).
    run_stage write-owner python3 scripts/check_write_owner.py --self-test
    run_stage mcp-schema python3 scripts/check_mcp_schema.py
    run_stage mcp-sdk bash scripts/check_mcp_sdk.sh
    run_stage install-offline bash scripts/test_install_offline.sh
    run_stage install-selfcheck bash scripts/test_install_selfcheck.sh
    run_stage upgrade-rollback bash scripts/test_upgrade_rollback.sh
    run_stage ops-status bash scripts/test_ops_status.sh
    run_stage ops-bundle bash scripts/test_ops_bundle.sh
    run_stage release-docs bash scripts/test_release_manifest.sh
    run_stage bench-smoke bash scripts/test_bench_100gb.sh
    # Every other stage runs Rust or node code; this one opens a browser. Without it a
    # broken bundle could pass the whole gate.
    run_stage ui-e2e bash scripts/check_ui_e2e.sh
    # Pixels: owns its serve root, rebuilds a stale bundle, skips (recorded) when it cannot
    # judge instead of failing for the wrong reason.
    run_stage ui-visual bash scripts/check_visual_gate.sh
    run_stage pilot-kit-smoke bash scripts/test_pilot_kit.sh
    run_stage pilot-intake-smoke bash scripts/test_pilot_intake.sh
    VERIFY_BIN=target/release/csvx
    [ -x "$VERIFY_BIN" ] || VERIFY_BIN=target/debug/csvx
    if [ -x "$VERIFY_BIN" ]; then
      run_stage verify-negative env BIN="$VERIFY_BIN" bash scripts/verify_dist_negative.sh
      run_stage stats-negative bash scripts/check_agent_stats_negative.sh
      run_stage phase-negative bash scripts/check_phase_times_negative.sh
    else
      printf '== verify-negative skipped: no release/debug binary ==\n'
    fi
    print_stage_times
    # A skipped stage exits 0, so it sits in the timings next to the stages that actually
    # measured something. Naming it here is what keeps "could not measure" from reading as
    # "passed": the browser stages record their skips outside the tree.
    gate_skips="$(python3 scripts/lib/gate_skips.py line 2>/dev/null || true)"
    if [ -n "$gate_skips" ]; then
      printf '== %s ==\n' "$gate_skips"
    fi
    # A gate that got twice as slow still prints the same cheerful line; comparing with
    # the recorded baseline is what makes the slowdown visible.
    run_stage gate-times python3 scripts/check_gate_times.py
    echo "== gate passed =="
    ;;
  *)
    echo "usage: $0 check [crate] | test <cargo test args> | gate" >&2
    exit 2
    ;;
esac
