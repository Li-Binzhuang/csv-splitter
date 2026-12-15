#!/usr/bin/env bash
# 「照 docs/QUICKSTART_AGENT.md 做一遍」的可重跑检查。
#
# 做法同 scripts/check_deploy_doc.sh：**服务的是文档承诺过的东西**，而且它跑的命令必须在文档原文里
# 还能 grep 到——文档改了、脚本没跟着改，就先红（不是「脚本验自己抄的命令」）。
#
#   bash scripts/check_quickstart_doc.sh
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
BIN=${CSVX_BIN:-$ROOT/target/debug/csvx}
DOC=docs/QUICKSTART_AGENT.md

fail() { echo "FAIL: $*" >&2; echo "quickstart_doc=fail" >&2; exit 1; }

[[ -x "$BIN" ]] || fail "没有二进制：$BIN（先 cargo build -p csvx-cli）"
[[ -f "$DOC" ]] || fail "缺 $DOC"

# ① 文档原文里必须还写着这些命令/端点。少一条就是「文档与脚本分岔」。
for needle in \
  '"args": ["mcp", "--root"' \
  'csvx agent serve --root' \
  '/agent/v1/sessions' \
  '/agent/v1/sessions/$SESSION/actions' \
  'GET /sessions/{id}/audit' \
  'csvx agent replay' \
  'bash scripts/install_skill.sh' \
  'csvx convert' \
  'csvx report' \
  'TRY_CSVX.sh'
do
  grep -qF "$needle" "$DOC" || fail "文档里已经没有「$needle」——脚本比文档多了东西"
done
printf '  ok   the commands below are still written down in %s\n' "$DOC"

WORK=$(mktemp -d)
PORT=${CSVX_QS_PORT:-18471}
trap '[[ -n "${API_PID:-}" ]] && kill "$API_PID" 2>/dev/null; rm -rf "$WORK"' EXIT

export HOME="$WORK/home"; mkdir -p "$HOME" "$WORK/data"
printf 'id,city,amount\n1,北京,400\n2,上海,1200\n' > "$WORK/data/t.csv"

# ② MCP：doc 说 `csvx mcp --root …` 能起 stdio 服务；这里只验证它接受这组参数并不立刻报错退出。
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"qs-check","version":"0"}}}\n' \
  | timeout 15 "$BIN" mcp --root "$WORK/data" >"$WORK/mcp.log" 2>&1 || true
grep -q '"result"' "$WORK/mcp.log" || fail "MCP initialize 没有返回 result（日志：$(head -2 "$WORK/mcp.log")）"
printf '  ok   mcp initialize answers over stdio\n'

# ③ HTTP Agent API：doc 的三步（建会话 → 带 token 调用 → 读 audit）
"$BIN" agent serve --root "$WORK/data" --addr "127.0.0.1:$PORT" >"$WORK/agent.log" 2>&1 &
API_PID=$!
for _ in $(seq 1 50); do
  curl -sf "http://127.0.0.1:$PORT/agent/v1/sessions" -o /dev/null 2>/dev/null && break
  sleep 0.1
done
SESSION_JSON=$(curl -sS -X POST "http://127.0.0.1:$PORT/agent/v1/sessions" \
  -H 'Content-Type: application/json' -d '{"agent":"quickstart-check"}')
# macOS 的 BSD sed 不认 \1 之外的写法差异太多，这里用 python 取字段（稳）。
SESSION=$(printf '%s' "$SESSION_JSON" | python3 -c 'import json,sys;print(json.load(sys.stdin)["sessionId"])')
TOKEN=$(printf '%s' "$SESSION_JSON" | python3 -c 'import json,sys;print(json.load(sys.stdin)["token"])')
[[ -n "$SESSION" && -n "$TOKEN" ]] || fail "建会话没有给出 sessionId/token：$SESSION_JSON"

ACTION=$(curl -sS -X POST "http://127.0.0.1:$PORT/agent/v1/sessions/$SESSION/actions" \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"tool":"csvx_schema","arguments":{"path":"t.csv"}}')
printf '%s' "$ACTION" | grep -q '"status":"ok"' || fail "文档里的 csvx_schema 调用失败：$ACTION"
# output 是被转义的 JSON 字符串，直接 grep "rows":2 找不到——解析一层再看。
printf '%s' "$ACTION" | python3 -c '
import json, sys
action = json.load(sys.stdin)
output = json.loads(action["output"])
assert output["rows"] == 2, output
assert len(output["columns"]) == 3, output
' || fail "csvx_schema 没报出 2 行 3 列：$ACTION"
printf '  ok   session + token + csvx_schema (rows=2)\n'

curl -sS "http://127.0.0.1:$PORT/agent/v1/sessions/$SESSION/audit" -H "Authorization: Bearer $TOKEN" \
  | grep -q '"lines":' || fail "audit 没有返回 lines 计数"
printf '  ok   audit lists the session\n'

# ④ 文档里的 Excel 两条命令
"$BIN" convert "$WORK/data/t.csv" --format xlsx -o "$WORK/data/t.xlsx" --highlight "amount>1000:red" >/dev/null 2>&1 \
  || fail "文档里的 convert --format xlsx 失败"
[[ -s "$WORK/data/t.xlsx" ]] || fail "convert 没有产出 xlsx"
printf '  ok   convert --format xlsx --highlight\n'

# doc 里 report 的示例必须真能跑（第一版就靠这条抓出文档是错的，见 docs/QUICKSTART_AGENT.md 的修复记录）
# 同样不在 BSD sed 上冒险：用 python 从文档里抠出 --spec-text 后面引号里的内容。
REPORT_SPEC=$("$BIN" --version >/dev/null && python3 -c '
import re, sys, pathlib
doc = pathlib.Path(sys.argv[1]).read_text()
# 只取**和 --format xlsx 同行**的那条示例：datecounts 之类只有 md 支持，拿它验 xlsx 是假失败。
hit = re.search(r"report .*?--spec-text[ \\]+\x27([^\x27]*)\x27[^\n]*--format xlsx", doc)
print(hit.group(1) if hit else "")
' "$DOC")
[[ -n "$REPORT_SPEC" ]] || fail "文档里找不到 report --spec-text 的示例"
"$BIN" report "$WORK/data/t.csv" --spec-text "$REPORT_SPEC" --format xlsx -o "$WORK/data/r.xlsx" >/dev/null 2>&1 \
  || fail "文档里的 report 示例跑不通（spec-text='$REPORT_SPEC'）"
[[ -s "$WORK/data/r.xlsx" ]] || fail "report 没有产出 xlsx"
printf '  ok   report --spec-text %s → xlsx\n' "$REPORT_SPEC"

# ⑤ 文档里的 skill 安装
DSH_HOME="$WORK/dsh" bash scripts/install_skill.sh >"$WORK/skill.log" 2>&1 || fail "install_skill.sh 失败：$(head -2 "$WORK/skill.log")"
[[ -f "$WORK/dsh/skills/csvx-data/SKILL.md" ]] || fail "install_skill.sh 没把 SKILL.md 装到 \$DSH_HOME/skills/csvx-data/"
printf '  ok   install_skill.sh puts SKILL.md under DSH_HOME\n'

printf 'quickstart_doc=ok\n'
