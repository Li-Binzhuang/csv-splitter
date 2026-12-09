# csvx 夜间检查点（2026-12-09 18:34）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1748**：`区 NX` 关闭：两标签之间不再「串味」——修前在 a 上点撤销会把 b 的编辑撤掉, fix, accepted
  - 证据：补记：本轮 `report.rs`/`serve.rs` 的改动未过 `cargo fmt`（CI 的 Format 步骤红），已 `cargo fmt` 并复跑 `report_lang_zh` → **1 passed**
  - 证据：验收：前端 `npm test` → **951/951 passed**（新增 `sheetswitch.test.mjs` 2 条）；真机（`/tmp/mt*.mjs`）
  - 证据：验收：`cargo test -p csvx-cli --test cli report_lang_zh` → **1 passed**；前端 `npm test` → **944/944 passed**；`cargo test -p csvx-cli --test docs` → **25 passed**、`--test contract` → **6 passed**
- **Round 1747**：`区 NY` 关闭：`--lang zh` 只翻译报表家具，数据一个字符都不动, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1746**：`区 NZ` 关闭：五步耗时留下时间序列，能回答「这周是不是悄悄变慢了」, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×15（最近 2026-12-09 18:25，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O1 工具栏「journal N · cache N · scroll Nms」这类内部计数
- [ ] 区 O2 两标签同时改**同一张表**的冲突提示
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `f4c0a587 fix(ui): a notice belongs to the sheet that was written, not to the window`
- `4466e68c test(frontend): register menuitem in the npm test list`
- `96442766 feat(menu): a disabled row says why it is inert, never reported as missing`
- `11806dbf docs: round 1044 record and night checkpoint`
- `a3eba7ef feat(report): --lang zh translates the report's furniture, never its data`
- `e0232933 feat(gate): the workflow timings keep a series, not just a budget`
- `66c3cb77 feat(gate): the five-step workflow is a stage, with a budget per step`
- `504ef638 refactor(scripts): one openSheet helper, so the hash-navigation bug cannot come back`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
