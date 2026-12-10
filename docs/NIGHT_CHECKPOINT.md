# csvx 夜间检查点（2026-12-10 11:04）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1783**：`区 O32` 第二批抽样：1 条接线、2 条实测跑不过并改成事实, test, accepted
  - 证据：验收：`bash scripts/check_ui_e2e.sh` → **exit=0 / `ui-e2e: ok`**，六段 **4/4 · 7/7 · 5/5 · 6/6 · 3/3 · 18/18**；`e2e_wiring=ok scripts=26 wired=10 exempt=16`
  - 证据：一、**`check_exportcolumns_e2e` 3/3 通过 → 接线**（此前理由是「跑一次约 40s，等预算」——**没有测过**）
  - 证据：二、**两条实测跑不过，理由从判断改成事实**：`check_range_e2e` 设 1000/5000 后对话描述是「amount 不小于 30」；
- **Round 1782**：`区 O32` 抽样实测：三条「豁免」全是判断，实测都能跑——已接线，`ui-e2e` 变 5 个脚本, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1781**：`区 O31` 关闭：E2E 脚本要么进门禁、要么写清为什么进不去, ci, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×19（最近 2026-12-09 19:14，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O38
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `1aa3bdde test(e2e): three exempt scripts were judgements, not facts — all three run green and are wired`
- `0eef384b test(e2e): the last two quiet failures are loud now`
- `c025d43f test(e2e): a failing browser check names the assertion that failed`
- `6b37f805 perf(gate): the whole gate has a wall-clock budget, and going over it names the stages`
- `05191756 test(e2e): three scripts that were exempt on paper now run in the ui-e2e stage`
- `2d01e262 ci(gate): an E2E script is either wired into a stage or says why it cannot be`
- `829af672 fix(e2e): the pivot chart script has been broken since the dialog was renamed`
- `bf86b7c1 test(help): the suggestion threshold survives a holdout it was not tuned on`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
