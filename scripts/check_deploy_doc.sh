#!/usr/bin/env bash
# 「照 docs/DEPLOY.md 做一遍」的可重跑检查。
#
# 12-15 两次陌生人走查都撞出真错（产物名过期、校验文件写路径导致 `-c` 必失败）。人记得做这件事不可靠，
# 所以这里把它做成脚本：从**发布物本身**出发，只做文档承诺过的那些事，任何一条不成立就红。
#
#   bash scripts/check_deploy_doc.sh                # 用 dist/ 里最新的 tar.gz
#   bash scripts/check_deploy_doc.sh <tar.gz>       # 指定一个
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)

fail() { echo "FAIL: $*" >&2; echo "deploy_doc=fail" >&2; exit 1; }

# 只认**发布物**：`csvx-<版本>-<平台>.tar.gz`。`dist/csvx-macos-arm64.tar.gz` 是 package.sh 的本地检查产物，
# 拿它当发布物会被这里的名字/版本检查挡下（12-15 实测：按 mtime 取最新会挑到它）。
CARGO_VERSION=$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)
TAR=${1:-}
if [[ -z "$TAR" ]]; then
  TAR=$(ls -t dist/csvx-"$CARGO_VERSION"-*.tar.gz 2>/dev/null | head -1)
fi
[[ -n "$TAR" && -f "$TAR" ]] || { echo "missing artifact: 先跑 scripts/package_release.sh" >&2; echo "deploy_doc=fail" >&2; exit 1; }
NAME=$(basename "$TAR")
printf '  ok   artifact %s (%.1f MB)\n' "$NAME" "$(echo "$(wc -c < "$TAR") / 1048576" | bc -l 2>/dev/null || echo 0)"

# ⑥ 先确认「脚本跑的命令」在文档里真的写着：不然它只是「验自己抄下来的命令」。
# 文档改了命令、脚本没跟着改时，这里先红，逼两边一起动（12-15 收尾确认）。
DOC=docs/DEPLOY.md
[[ -f "$DOC" ]] || fail "缺 $DOC"
for needle in 'check_deploy_doc.sh' 'tar.gz' 'START_CSVX.command' 'csvx demo' 'preview' 'serve --check'; do
  grep -qF "$needle" "$DOC" || fail "文档里已经没有「$needle」——脚本跑的命令和文档脱节了"
done
printf '  ok   the commands this script runs are still written down in docs/DEPLOY.md\n'

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# ① 校验文件必须写**裸文件名**，且拷到别处也能 `-c`（12-15 的缺陷就是这条）
[[ -f "$TAR.sha256" ]] || fail "缺 $NAME.sha256"
cp "$TAR" "$TAR.sha256" "$WORK/"
if grep -q '/' "$WORK/$NAME.sha256"; then
  fail ".sha256 里写了路径，拷到别处 -c 必失败"
fi
( cd "$WORK" && shasum -a 256 -c "$NAME.sha256" >/dev/null ) || fail "checksum 在拷到别处后校验失败"
printf '  ok   checksum verifies after copying the artifact\n'

# ② 文档说的产物名与版本号：`csvx-<版本>-<平台>.tar.gz`，且二进制自证版本
case "$NAME" in
  "csvx-$CARGO_VERSION-"*) : ;;
  *) fail "产物名 $NAME 与 Cargo.toml 版本 $CARGO_VERSION 不一致" ;;
esac
tar -xzf "$WORK/$NAME" -C "$WORK"
DIR=$(find "$WORK" -maxdepth 1 -mindepth 1 -type d | head -1)
shipped=$("$DIR/csvx" --version | awk '{print $2}')
[[ "$shipped" == "$CARGO_VERSION" ]] || fail "--version 说 $shipped，Cargo.toml 说 $CARGO_VERSION"
printf '  ok   artifact name and --version agree (%s)\n' "$CARGO_VERSION"

# ③ 文档里列的解压目录内容
for member in csvx web START_CSVX.command data; do
  [[ -e "$DIR/$member" ]] || fail "解压后缺 $member（文档写了它在）"
done
printf '  ok   unpacked layout has csvx / web / START_CSVX.command / data\n'

# ④ 文档的「最小验证」三条命令
export HOME="$WORK/home"; mkdir -p "$HOME"
"$DIR/csvx" demo -o "$WORK/demo" >/dev/null 2>&1 || fail "demo 没产出文件"
[[ -s "$WORK/demo/orders.csv" ]] || fail "demo 没有写出 orders.csv"
"$DIR/csvx" preview "$WORK/demo/orders.csv" --rows 3 >"$WORK/preview.log" 2>&1 || fail "preview --rows 3 失败"
grep -qi 'cust_no' "$WORK/preview.log" || fail "preview 没有打印表头"
printf '  ok   demo + preview --rows 3\n'

# ⑤ 文档里的自检：目录存在时全 ok
"$DIR/csvx" serve --check --root "$WORK/demo" --port 0 >"$WORK/check.log" 2>&1 || fail "serve --check 在可读目录上失败"
grep -q '== configuration ok ==' "$WORK/check.log" || fail "serve --check 没有给出 configuration ok"
printf '  ok   serve --check on a readable directory\n'

printf 'deploy_doc=ok\n'
