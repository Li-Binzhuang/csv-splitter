# csvx 夜间检查点（2026-12-09 18:29）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1747**：`区 NY` 关闭：`--lang zh` 只翻译报表家具，数据一个字符都不动, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test cli report_lang_zh` → **1 passed**；前端 `npm test` → **944/944 passed**；`cargo test -p csvx-cli --test docs` → **25 passed**、`--test contract` → **6 passed**
  - 证据：验收：`python3 scripts/lib/workflow_history.py` → **`workflow_history_self_test_failures=0`**（5 条：首轮为基准/持平/缺失步不编造/行数/异机不混）；
  - 证据：`bash scripts/check_workflow_gate.sh` 连跑后 **`docs/WORKFLOW_HISTORY.json` 有 2 条**；`bash scripts/dev.sh gate` →
- **Round 1746**：`区 NZ` 关闭：五步耗时留下时间序列，能回答「这周是不是悄悄变慢了」, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1745**：`区 NX` 关闭：工作流五步成了 gate 阶段，每步预算 2×；两次连跑稳定, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×15（最近 2026-12-09 18:25，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 NX 工作流里**第 6 步**：并发/多标签
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `a3eba7ef feat(report): --lang zh translates the report's furniture, never its data`
- `e0232933 feat(gate): the workflow timings keep a series, not just a budget`
- `66c3cb77 feat(gate): the five-step workflow is a stage, with a budget per step`
- `504ef638 refactor(scripts): one openSheet helper, so the hash-navigation bug cannot come back`
- `227e7bdf feat(palette): open a sheet by name from the command palette`
- `0633871e test(scroll): the benchmark quotes the page when it sees no rows; macOS gate is green`
- `6b289f78 test(scroll): one failure message instead of two; and 区 NB was already done in round 1042`
- `9ada10c1 feat(gate): a scroll benchmark that starts its own stack, and a lesson that came back`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
