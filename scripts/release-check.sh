#!/usr/bin/env bash
# "Would a user be able to run what we ship?"
#
# Packages the local release binary the way the release workflow does, unpacks it in a
# clean directory, and runs the three things the documentation promises a user can do:
#   --version, demo, serve (then /health, /spec, and a SIGTERM shutdown).
#
# This is the closest local equivalent to downloading a release artifact, and it exercises
# scripts/package.sh — the same script the workflow calls.
set -euo pipefail
cd "$(dirname "$0")/.."

# `--target` lets the same script check a non-native build (Intel macOS on an arm64
# machine, for example), which is the cheapest way to exercise a matrix entry locally.
TARGET=""
if [ "${1:-}" = "--target" ]; then
  TARGET="${2:?usage: release-check.sh [--target <triple>]}"
fi
case "${TARGET:-$(uname -m)}" in
  aarch64-apple-darwin|arm64) ARTIFACT="csvx-macos-arm64" ;;
  x86_64-apple-darwin|x86_64) ARTIFACT="csvx-macos-x86_64" ;;
  x86_64-unknown-linux-gnu) ARTIFACT="csvx-linux-x86_64" ;;
  x86_64-pc-windows-msvc) ARTIFACT="csvx-windows-x86_64" ;;
  *) ARTIFACT="csvx-$(uname -s | tr 'A-Z' 'a-z')-$(uname -m)" ;;
esac
if [ -n "$TARGET" ]; then
  bash scripts/package.sh --build "$ARTIFACT" "$TARGET" >/dev/null
else
  bash scripts/package.sh --build "$ARTIFACT" >/dev/null
fi
ASSET="dist/$ARTIFACT.tar.gz"
[ -f "$ASSET" ] || { echo "FAIL: $ASSET missing" >&2; exit 1; }
[ -f "$ASSET.sha256" ] || { echo "FAIL: checksum missing" >&2; exit 1; }
# Verified, not merely present: a checksum nobody compares is decoration.
( cd dist && if command -v shasum >/dev/null 2>&1; then shasum -a 256 -c "$(basename "$ASSET").sha256" >/dev/null; else sha256sum -c "$(basename "$ASSET").sha256" >/dev/null; fi ) \
  || { echo "FAIL: checksum does not match the artifact" >&2; exit 1; }
printf '  ok   checksum matches\n' 

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"
tar xzf "$OLDPWD/$ASSET"
[ -x ./csvx ] || { echo "FAIL: binary is not executable after unpacking" >&2; exit 1; }

printf '  ok   unpacked artifact (%s bytes)\n' "$(wc -c < "./csvx" | tr -d ' ')"

# Cheapest consistency check available: does the page only point at files that are actually in the tarball? It needs no server, so it
# runs before anything else touches the artifact — a stale dist copied with a newer index.html fails here, not on a user's screen.
if [ -d ./web ]; then
  if ! python3 "$OLDPWD/scripts/check_web_assets.py" ./web > web-assets.log 2>&1; then
    cat web-assets.log >&2
    echo "FAIL: the shipped frontend references files it does not contain" >&2
    exit 1
  fi
  printf '  ok   %s\n' "$(tail -1 web-assets.log)"
fi

VERSION="$(./csvx --version)"
case "$VERSION" in
  csvx*) printf '  ok   --version: %s\n' "$VERSION" ;;
  *) echo "FAIL: --version printed $VERSION" >&2; exit 1 ;;
esac
# 第二层：打进去的那个二进制要**自证身份**——版本号必须与 Cargo.toml 一致。
# 只查「能跑 --version」是不够的：旧二进制同样能打印自己的旧版本号，用户拿到的就是上一版的行为，
# 而我们修过的问题在他那里还在（12-14 干净环境实测就是这个症状：页面报「服务还没起来」）。
# 注意：这里已经 cd 到临时目录了，Cargo.toml 要用 $OLDPWD 指回仓库。
CARGO_VERSION="$(awk -F\" '/^version = /{print $2; exit}' "$OLDPWD/Cargo.toml")"
SHIPPED_VERSION="$(printf '%s' "$VERSION" | awk '{print $2}')"
if [ "$SHIPPED_VERSION" != "$CARGO_VERSION" ]; then
  echo "FAIL: shipped $SHIPPED_VERSION, Cargo.toml says $CARGO_VERSION — 打包了旧货" >&2
  exit 1
fi
printf '  ok   version matches Cargo.toml (%s)\n' "$CARGO_VERSION"

./csvx demo -o demo >/dev/null 2>&1
[ -s demo/orders.csv ] || { echo "FAIL: demo produced no file" >&2; exit 1; }
printf '  ok   demo wrote %s bytes\n' "$(wc -c < demo/orders.csv | tr -d ' ')"
# The artifact's own configuration check, on a directory that exists now.
./csvx serve --check --root demo --addr 127.0.0.1:0 > check.log 2>&1 || {
  cat check.log >&2; echo "FAIL: the artifact's own configuration check failed" >&2; exit 1; }
printf '  ok   serve --check\n'
# 干净 HOME：用户机器上没有我们的任何既有配置。这一步曾经暴露过「服务在跑、页面却说服务没起来」。
mkdir -p "$WORK/home"
export HOME="$WORK/home"
./csvx serve --root demo --port 8790 > serve.log 2>&1 &
SPID=$!
for _ in $(seq 1 40); do
  curl -sf "127.0.0.1:8790/health" >/dev/null 2>&1 && break
  sleep 0.25
done
HEALTH="$(curl -s "127.0.0.1:8790/health")"
SPEC="$(curl -s "127.0.0.1:8790/spec")"
ROW="$(curl -s "127.0.0.1:8790/rows?path=orders.csv&count=1")"
case "$HEALTH" in *'"ready":true'*) printf '  ok   /health ready\n' ;; *) echo "FAIL: /health $HEALTH" >&2; exit 1 ;; esac
case "$SPEC" in *'"reads"'*) printf '  ok   /spec answered\n' ;; *) echo "FAIL: /spec $SPEC" >&2; exit 1 ;; esac
case "$ROW" in *'"rowKeys"'*) printf '  ok   /rows answered with keys\n' ;; *) echo "FAIL: /rows $ROW" >&2; exit 1 ;; esac

# The frontend is the product a first-time user meets, and shipping the binary alone used to mean an installed release could only
# show the built-in page. Two checks, from the unpacked artifact only:
#   1. the page that is actually served is the real app, not the fallback;
#   2. every asset that page references is inside the tarball — a stale or half-copied dist otherwise looks fine here and breaks
#      on the user's machine.
if [ -d ./web ]; then
  PAGE="$(curl -s "127.0.0.1:8790/")"
  case "$PAGE" in
    *"<title>csvx workbench</title>"*) printf '  ok   / serves the built frontend\n' ;;
    *) echo "FAIL: / is not the built frontend (still the built-in viewer?)" >&2; exit 1 ;;
  esac
  ASSETS="$(printf '%s' "$PAGE" | grep -oE '/assets/[A-Za-z0-9._-]+\.(js|css)' | sort -u)"
  [ -n "$ASSETS" ] || { echo "FAIL: index.html references no assets" >&2; exit 1; }
  for asset in $ASSETS; do
    code="$(curl -s -o /dev/null -w '%{http_code}' "127.0.0.1:8790$asset")"
    [ "$code" = "200" ] || { echo "FAIL: $asset answered $code" >&2; exit 1; }
    [ -f "./web${asset}" ] || { echo "FAIL: $asset is served but missing from the tarball" >&2; exit 1; }
  done
  printf '  ok   %s referenced asset(s) present and served\n' "$(printf '%s\n' "$ASSETS" | wc -l | tr -d ' ')"
else
  # Not a failure: a release built without a frontend still works, it just shows the built-in viewer. Say so loudly, because a
  # green check here must not be read as "the app shipped".
  printf '  warn no web/ in the artifact — / falls back to the built-in viewer\n'
fi

kill -TERM "$SPID"
for _ in $(seq 1 40); do kill -0 "$SPID" 2>/dev/null || break; sleep 0.25; done
if kill -0 "$SPID" 2>/dev/null; then echo "FAIL: server did not exit on SIGTERM" >&2; exit 1; fi
printf '  ok   SIGTERM shutdown\n'

echo "== release check passed: $(basename "$ASSET") =="
