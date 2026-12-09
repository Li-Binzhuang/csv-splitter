#!/bin/sh
# Install the local pre-commit hook that runs the docs flag guard.
#
# The guard lives in `cargo test -p csvx-cli --test docs` and is the only thing that reads every
# markdown file for option names the CLI does not accept. It has caught the same mistake six times, and
# every time on CI, after the gate had already passed — because a sentence written after the gate ran is
# still a sentence. A hook makes the feedback loop seconds long and, more importantly, real: it runs the
# guard itself rather than a copy of its rules (a copy was tried in round 1710 and disagreed with it).
set -e
root=$(git rev-parse --show-toplevel)
hook="$root/.git/hooks/pre-commit"
cat > "$hook" <<'HOOK'
#!/bin/sh
set -e
staged=$(git diff --cached --name-only)
case "$staged" in
  *progress.md*|*docs/*.md*|*crates/cli/tests/docs.rs*)
    export PATH="$HOME/.cargo/bin:$PATH"
    if ! cargo test -p csvx-cli --test docs --quiet 2>&1 | tail -5 | grep -q "test result: ok"; then
      echo "pre-commit: docs flag guard failed — run: cargo test -p csvx-cli --test docs"
      exit 1
    fi
    ;;
esac
HOOK
chmod +x "$hook"
echo "installed $hook"
