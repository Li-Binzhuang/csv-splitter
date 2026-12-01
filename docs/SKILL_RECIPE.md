# 不用 GUI 也能干活：csvx skill / MCP 端到端示例

这份文档用一个真实任务证明「前端可以不接 agent，也不会挡路」：

> 打开表 → 看清结构 → 筛选 → 改单元格 → 批量事务 → 导出 xlsx

每一步都是 MCP 工具（`csvx-data-workbench` skill 背后的同一批 23 个工具），
**不经过任何 LLM、审批或 Agent 会话**。前端同理：它只消费 `/schema /rows /filter /edit /pivot /chart /export`，
整个 `frontend/src` 里没有一处 `/agent/v1` 调用。

## 1. 工具面确认

| 检查 | 结果 |
|---|---|
| MCP 工具数 | **23**（`csvx_schema`、`csvx_view`、`csvx_filter`、`csvx_search`、`csvx_edit_*`、`csvx_convert`、`csvx_job_*`、`csvx_report`、`csvx_gate`、`csvx_cache_*` …） |
| `inputSchema` 一致性 | `python3 scripts/check_mcp_schema.py` → `mcp_schema_fields=43`、`mcp_schema_shape_errors=0`、`mcp_schema=ok` |

列出工具（标准 MCP stdio，两行 JSON-RPC 即可）：

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"recipe","version":"1"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
| csvx mcp
# => tool count: 23
```

## 2. 端到端任务（真实输出）

准备一份可写副本（示例用 20,120 行的 `orders.csv`）：

```bash
mkdir -p /tmp/csvx-skill-run && cp orders.csv /tmp/csvx-skill-run/
```

然后按顺序调用工具（`_root` 指向副本所在目录）：

| 步骤 | 工具 | 参数 | 真实输出 |
|---|---|---|---|
| 看结构 | `csvx_schema` | `path=orders.csv` | `{"rows":20120,"count":6,"columns":[{"name":"id",...},{"name":"city","kind":"text"},{"name":"amount","kind":"number"},…]}` |
| 筛选 | `csvx_filter` | `where=city=CDMX&limit=3` | `{"scanned":20120,"matched":4017,"rows":[8,12,13]}` |
| 改单元格 | `csvx_edit_set` | `row=1&col=city&value=CDMX` | `✓ set row 1 'city' = 'CDMX'` + `{"op":"set","journal":"…/orders.csv.journal"}` |
| 回读确认 | `csvx_view` | `start=0&count=1` | `{"rows":[["0","C042989","CDMX","2639.00","","2026-08-15"]]}` |
| 批量事务 | `csvx_edit_apply` | `ops=set:2:city:Tijuana` | `{"op":"transaction","operations":1,"applied":3,"atomic":true}` |
| 导出 xlsx | `csvx_convert` | `format=xlsx&out=orders.xlsx` | `✓ converted orders.csv → orders.xlsx (696 KB)` |

一次跑完的脚本（可直接复制）：

```python
import json, subprocess
ROOT = "/tmp/csvx-skill-run"
calls = [
    ("csvx_schema", {"path": "orders.csv"}),
    ("csvx_filter", {"path": "orders.csv", "where": "city=CDMX", "limit": 3}),
    ("csvx_edit_set", {"path": "orders.csv", "row": 1, "col": "city", "value": "CDMX"}),
    ("csvx_view", {"path": "orders.csv", "start": 0, "count": 1}),
    ("csvx_edit_apply", {"path": "orders.csv", "ops": "set:2:city:Tijuana"}),
    ("csvx_convert", {"path": "orders.csv", "format": "xlsx", "out": "orders.xlsx"}),
]
lines = [json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                     "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                                "clientInfo": {"name": "recipe", "version": "1"}}})]
for index, (name, args) in enumerate(calls, start=10):
    lines.append(json.dumps({"jsonrpc": "2.0", "id": index, "method": "tools/call",
                             "params": {"name": name, "arguments": {**args, "_root": ROOT}}}))
proc = subprocess.run(["csvx", "mcp"], input="\n".join(lines) + "\n",
                      capture_output=True, text=True, cwd=ROOT)
for line in proc.stdout.splitlines():
    msg = json.loads(line)
    if msg.get("id", 0) >= 10:
        print(calls[msg["id"] - 10][0],
              "\n".join(b.get("text", "") for b in msg["result"]["content"])[:200])
```

写操作全部**经 journal**（`orders.csv.journal`），可 `csvx_edit_undo` 回滚；
事务是原子的（`"atomic":true`），失败不会写一半。

## 3. 大数据实测：big.csv（5,000,000 行 / 282 MB）

对着常驻的 `csvx serve` 只读测三轮（macOS，本地磁盘）：

| 操作 | 命令 | 实测 |
|---|---|---|
| 看结构 | `GET /schema?path=big.csv` | **6.7 ms**，返回 7 列 |
| 打开首屏 | `GET /rows?path=big.csv&start=0&count=50` | **4.0 ms**，50 行 |
| 组合筛选计数 | `GET /filter?path=big.csv&where=amount>=500\|qty>=400` | **120 ms**，命中 **2,759,569** 行（扫描 5,000,000） |

也就是说「打开 → 看清 → 筛选」在 5 百万行上仍是**毫秒级到百毫秒级**，
不需要把数据搬进浏览器。

## 4. 导出保真：CSV → xlsx

同一份 `orders.csv` 导成 `orders.xlsx`（696 KB），用独立解析器核对：

| 检查 | 结果 |
|---|---|
| 行数 | xlsx **20,121** 行 = CSV **20,121** 行（含表头） |
| 单元格值 | 前 3 行逐列比对，**mismatch = 0** |
| 空格与日期 | 空 `note` 列按 xlsx 规则省略单元格（引用仍为 A1:F…，位置不变）；日期写成 Excel 序列值（`46249` = 2026-08-15），Excel 打开显示为日期 |

## 5. 与前端的边界

- 前端**不调用** `/agent/v1/*`，也没有 Agent 会话、审批、模型面板：`grep -rn '/agent' frontend/src` 为空。
- 前端只做「表格为主 + 少量菜单/工具」：打开、筛选、排序、行内编辑、导出、图表/透视这类只读或后端点表的操作。
- 想自动化、批量、可审计的活儿走本文这条路（skill / MCP / CLI），两条路共用同一份后端事实源。
