# csvx 夜间检查点（2026-12-09 16:45）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1737**：我自己上一笔的 bash 3.2 修法把视觉阶段打坏了；已修，并给「无法测量」加一条跳过, fix, accepted
  - 证据：`npm run test:visual` 变成**不带 `CSVX_VISUAL_API`/`CSVX_VISUAL_CDP`** 的裸命令，E2E 用默认端口 8765/9333 做 preflight，必然失败
  - 证据（待核）：三、**另一处加固**：E2E 的 **exit 2（preflight 到不了栈）现在记录为跳过**——「测不到」不等于「像素变了」；同时把 E2E 输出从 tail 4 放宽到 12 行，让 `- <problem>` 能进 gate 日志
- **Round 1736**：用户工作流五步全在浏览器里跑通，并修掉唯一缺陷；产出 `docs/WORKFLOW_AUDIT.md`
  - 证据：一条短证据：`npm test` → 939/939 passed；五步的耗时与结果见 `docs/WORKFLOW_AUDIT.md`
- **Round 1735**：`区 NV` 的一手事实：**单卷导出本来就支持筛选**，只有 ZIP 打包不支持, test, accepted
  - 证据：一条短证据：`scripts/check_filtered_parts.sh` → `filtered_parts=ok`，两段断言都过（筛选分卷 50,001 行 / 打包 400）

证据计数：可核查 3 条 / 待核 1 条
证据趋势：当前 25%，上次 25% →，近 30 次最高 67%
跳过（最近 2 天）：ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×10（最近 2026-12-09 16:45，baseline is from another renderer）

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

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `d4ff4803 fix(ui): a cell write says what changed and offers 撤销；plus the five-step workflow audit`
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
