# csvx 夜间检查点（2026-12-09 16:44）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1736**：用户工作流五步全在浏览器里跑通，并修掉唯一缺陷；产出 `docs/WORKFLOW_AUDIT.md`
  - 证据：一条短证据：`npm test` → 939/939 passed；五步的耗时与结果见 `docs/WORKFLOW_AUDIT.md`
- **Round 1735**：`区 NV` 的一手事实：**单卷导出本来就支持筛选**，只有 ZIP 打包不支持, test, accepted
  - 证据：一条短证据：`scripts/check_filtered_parts.sh` → `filtered_parts=ok`，两段断言都过（筛选分卷 50,001 行 / 打包 400）
- **Round 1734**：`区 NA` 关闭：200k 夹具下**真浏览器**跑通 27/27, test, accepted
  - 证据：一条短证据：`check_exportcap_e2e.mjs` → 27/27 passed
  - 证据（待核）：二、**为什么之前炸在对话框**：4 行的 `t.csv` 上「分卷导出」这一屏根本不会出现，7 条断言因此**在错误的表上静默跑过**——直到某条等不到对话框才暴露

证据计数：可核查 3 条 / 待核 1 条
证据趋势：当前 25%，上次 44% ↓，近 30 次最高 67%
跳过（最近 2 天）：ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×8（最近 2026-12-09 15:18，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `66ab2caa fix(ui): a cell write says what changed and offers 撤销；plus the five-step workflow audit`
- `9d04f5ee docs: round 1044 — the menu helper now starts from either bar state`
- `2180dd2e test(e2e): reach 文件→导出列 from both menu-bar states, one assertion each`
- `a7fa3caf refactor(e2e): the menu helper plans from the bar's state, not Escape-and-click`
- `1df4810b docs: round 1735 evidence carries both the script name and the numbers`
- `c52857ce test(export): a script that asks the filtered-parts question out loud`
- `6daff95f docs: per-volume export already honours a filter; only the ZIP pack refuses one`
- `a7657798 docs: round 1734 keeps a short named sentence beside the long one`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
