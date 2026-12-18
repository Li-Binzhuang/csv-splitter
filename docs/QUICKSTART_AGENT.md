# csvx Agent quickstart

Three ways to attach an agent; all use the same 23 MCP tools and the same
`root` boundary.

## Before you start

- **`csvx` on `PATH`**: use the binary shipped in the release tarball (`./csvx`), or build from source with
  `cargo build --release` and put `target/release/csvx` on `PATH`. Check with `csvx --version`.
- **A data directory with your CSV files**: every example below assumes `t.csv` exists inside `--root`.
  The five-minute tour at the bottom can create temporary data if you have none.
- **`jq`** for the HTTP examples (any JSON parser works): the session response is the only place the
  one-time token appears.

## 1. MCP (stdio)

```json
{
  "mcpServers": {
    "csvx": {
      "command": "/path/to/csvx",
      "args": ["mcp", "--root", "/path/to/data"]
    }
  }
}
```

`initialize` returns behavioral instructions; `resources/read csvx://agent`
returns the manifest with tools, workflow, safety and HTTP endpoint links.

## 2. HTTP Agent API

```bash
csvx agent serve --root /path/to/data --addr 127.0.0.1:8788
# Save the response: it is the only place the token is returned.
RESP=$(curl -sS -X POST http://127.0.0.1:8788/agent/v1/sessions \
  -H 'Content-Type: application/json' -d '{"agent":"demo"}')
SESSION=$(echo "$RESP" | jq -r .sessionId)
TOKEN=$(echo "$RESP" | jq -r .token)
```

Then use the returned one-time token:

```bash
curl -sS -X POST http://127.0.0.1:8788/agent/v1/sessions/$SESSION/actions \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"tool":"csvx_schema","arguments":{"path":"t.csv"}}'
```

Explore (every one of these needs `-H "Authorization: Bearer $TOKEN"`; without it the API answers
`401 {"error":"missing bearer token"}` — that includes the audit and runbook links):

```text
GET /sessions/{id}/audit        full JSONL (tool, arguments, status, duration)
GET /sessions/{id}/actions      final actions + approval state
GET /sessions/{id}/replay       clean actions for `csvx agent replay`
GET /sessions/{id}/curl         copyable curl script with approval hints
GET /sessions/{id}/runbook.md   one-page runbook
GET /sessions                multi-session counts (token required, no tokens returned)
```

Example:

```bash
curl -sS "http://127.0.0.1:8788/agent/v1/sessions/$SESSION/audit" \
  -H "Authorization: Bearer $TOKEN"
```

Destructive tools need `POST /approvals` first; without it the action returns 428.
A denied approval is 403, and an expired approval is 428 `approval expired`.

## 3. Built-in runner (OpenAI-compatible)

```bash
export CSVX_AGENT_API_KEY=...
csvx agent run --root /path/to/data \
  --endpoint https://.../chat/completions \
  --model DeepSeek-V4.1-Flash-1017-Ark-Economy \
  --skill skills/csvx-data/SKILL.md \
  --prompt 'Use csvx_schema on t.csv, then reply with the row count.'
```

Record and replay:

```bash
csvx agent run ... --trace run.jsonl
csvx agent replay --root /path/to/data --replay run.jsonl
```

## Skill

```bash
bash scripts/install_skill.sh
```

Copies `skills/csvx-data/SKILL.md` to `$DSH_HOME/skills/csvx-data/SKILL.md`.

## Excel

```bash
csvx convert data.csv --format xlsx -o data.xlsx \
  --highlight "amount>1000:red"
# xlsx reports only carry summary / columns / rows sections:
csvx report data.csv --spec-text 'summary,columns,rows' --format xlsx -o report.xlsx
# datecounts is a markdown/HTML section — it names a time column and a group column:
csvx report data.csv --spec-text 'datecounts,base_time:status' -o dates.md
```

## Five-minute tour

The tarball root has `TRY_CSVX.sh`; it creates temporary data and walks schema,
view, staged edit, materialise, report, xlsx and gate without network or keys.
It asserts schema rows, a report date, a non-empty xlsx and a passing gate.

## Safety

- single user, local only; no GUI;
- paths stay inside root;
- keys are read from the environment and never written to traces/audit;
- approvals are explicit and single-use;
- traces/audit contain data, treat them as sensitive.
