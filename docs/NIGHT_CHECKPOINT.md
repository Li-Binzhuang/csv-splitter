# csvx 夜间检查点（2026-12-09 20:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1781**：`区 O31` 关闭：E2E 脚本要么进门禁、要么写清为什么进不去, ci, accepted
  - 证据：验收：`bash scripts/check_ui_e2e.sh` → **`4/4 notice checks passed` + `7/7 checks passed` + `ui-e2e: ok`**（pivotchart 首次进 gate）；
  - 证据：`python3 scripts/check_e2e_wiring.py` → **`e2e_wiring=ok scripts=26 wired=6 exempt=20`**；自测 6 条通过；
  - 证据：一、**范围发现得比预想大**：不是 3 个，而是 **26 个 E2E 脚本里只有 6 个被任何门禁调用**——这正是 `check_pivotchart_e2e` 烂两轮没人发现的土壤
- **Round 1780**：`区 NF` 关闭：pivotchart E2E 改用共享菜单助手；**顺带发现它早已坏了两轮**
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1779**：`区 O30` 关闭：留出集复测——90% 正确率，阈值不是拟合出来的, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×19（最近 2026-12-09 19:14，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O32 20 条豁免里有多少是**过期的**
- [ ] 区 O33 gate 阶段数的**预算**
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `2d01e262 ci(gate): an E2E script is either wired into a stage or says why it cannot be`
- `829af672 fix(e2e): the pivot chart script has been broken since the dialog was renamed`
- `bf86b7c1 test(help): the suggestion threshold survives a holdout it was not tuned on`
- `6a996ad9 docs: note the network outage and what is waiting to be pushed`
- `e92a4eab fix(help): suggestions appear only when they are likely right`
- `b45df83c feat(a11y): a button-only dialog opens on its main action, except when that action deletes`
- `7b6a2d80 refactor(a11y): the restore decision is a named function with four cases`
- `b4c4eba8 feat(a11y): closing a dialog puts the keyboard back where it was`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
