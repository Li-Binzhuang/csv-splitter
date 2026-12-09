#!/bin/sh
# Install the local pre-commit hooks.
#
# Two checks live in cargo/gate commands that people forget to run by hand, and both have caught the same
# class of mistake after a push:
#
#   docs flag guard — `cargo test -p csvx-cli --test docs`
#   clippy with -D warnings — `cargo clippy --workspace --all-targets -- -D warnings`
#
# The second one is new: a doc comment left attached to nothing compiles under `cargo check` and passes the
# unit tests, and only fails the exact invocation the gate uses. A reminder in progress.md did not stop it, so
# it runs here instead.
set -e
root=$(git rev-parse --show-toplevel)
hook="$root/.git/hooks/pre-commit"
cat > "$hook" <<'HOOK'
#!/bin/sh
set -e
staged=$(git diff --cached --name-only)
export PATH="$HOME/.cargo/bin:$PATH"

case "$staged" in
  *progress.md*|*docs/*.md*|*crates/cli/tests/docs.rs*)
    if ! cargo test -p csvx-cli --test docs --quiet 2>&1 | tail -5 | grep -q "test result: ok"; then
      echo "pre-commit: docs flag guard failed — run: cargo test -p csvx-cli --test docs"
      exit 1
    fi
    ;;
esac

case "$staged" in
  *crates/*)
    if ! cargo clippy --workspace --all-targets --quiet -- -D warnings 2>&1 | tail -12 | grep -q . ; then
      :
    else
      echo "pre-commit: clippy -D warnings reported something — run: cargo clippy --workspace --all-targets -- -D warnings"
      exit 1
    fi
    ;;
esac
HOOK
chmod +x "$hook"
echo "installed $hook"
