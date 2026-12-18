# 外人走 `QUICKSTART_AGENT.md`：一次实走记录（2026-12-18 09:30）

**做法**：在 `/tmp/agent-walk-rerun-093157` 这个只有 `t.csv` 的干净目录，按文档第 2 节「HTTP Agent API」
一步一步执行；**只用文档写的东西**，`csvx` 用 release 形态的二进制（本机为 `target/debug/csvx` 4.2.0）。

## 走到的步骤与耗时（实测）

| 步骤 | 命令 | 结果 | 耗时 |
|---|---|---|---|
| 1 | `csvx agent serve --root /tmp/... --addr 127.0.0.1:8788` | 监听后 `GET /sessions` 无 token 返回 401（服务已在）| **471 ms** 到可连接 |
| 2 | `POST /agent/v1/sessions -d '{"agent":"demo2"}'` | `sessionId` + `token`（一次性）| **34 ms** |
| 3 | `POST /sessions/$SESSION/actions`（`csvx_schema` on `t.csv`）| `rows=2, columns=3` | **315.8 ms** |
| 4 | `GET /sessions/$SESSION/audit`（带 token）| 2 行 JSONL，HTTP 200 | **1.0 ms** |
| 5 | `GET /sessions/$SESSION/runbook.md`（带 token）| 一页 runbook，HTTP 200 | **0.6 ms** |

**结论：HTTP 这一节在修完下面的第一处后可以走通；不是「应该可行」。**

## 第一处「文档没教、但必须知道」——停在这里

**位置**：原文第 39–48 行的 Explore 列表（`GET /sessions/{id}/audit` 等）。文档只对
`/sessions` 写了「token required」，**没有说这些读接口也都要 `Authorization: Bearer $TOKEN`**。

**原样执行的证据**：不带 token 调用文档列出的第一个地址：

```
GET /sessions/$SESSION/audit  → 401 {"error":"missing bearer token"}
```

同样 401 的还有 `actions` / `replay` / `curl` / `runbook.md`。**一个外人会以为会话建完就能读。**

另有两处前置假设（不是 401，但同一次走查撞到）：文档没写 `csvx` 从哪来、`t.csv` 从哪来、
以及 `$SESSION` / `$TOKEN` 怎么从响应里取（响应字段名要读 JSON 才知道）。

## 补进文档的那句话（已改 `QUICKSTART_AGENT.md`）

1. 顶部新增 **Before you start**：二进制来源（release tarball / `cargo build --release`）、
   数据目录里要有 `t.csv`、HTTP 例子需要 `jq`；
2. HTTP 例子改为 `RESP=$(curl …)`，再用 `jq -r .sessionId` / `.token` 取两个值；
3. Explore 列表前明确：**每个 `/sessions/{id}/…` 读接口都要带 Bearer token**，否则是
   `401 {"error":"missing bearer token"}`，并补一条带 header 的 `audit` 示例。

## 没走的（诚实写清）

MCP stdio 的 `initialize`、`agent run`（需要外部 endpoint 与 key）、`install_skill.sh`、Excel 导出、
五/十分钟 tour —— 本轮只走了 **HTTP 一节**；它们仍只有「自己人走过」的记录。
