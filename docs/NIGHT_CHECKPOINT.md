# csvx 夜间检查点（2026-12-11 11:30）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1817**：`freeze` 9 s → **4.3 s**：同样把 sleep 换成等条件, perf, accepted
  - 证据：验收：`frontend/scripts/check_freeze_e2e.mjs` 单独跑 **4.3 s / 8/8 通过**（阶段计时原为 **9 s**）；
  - 证据：二、**累计效果**：`ui-e2e` 从 81.6 s 起，两轮已省约 10 s；下一步继续 `tabs`(8 s)/`range`(8 s)/`focus`(8 s)
- **Round 1816**：`ui-e2e` 里最贵的一段 15 s：把**固定 sleep** 换成等条件, perf, accepted
  - 证据：验收：`frontend/scripts/check_notice_e2e.mjs` 单独跑 **9.7 s / 4/4 通过**（改造前阶段计时 **15 s**，省约 5 s）；
  - 证据：一、**门禁预算 315.7 s > 300 s（超 15.7 s）**，`ui-e2e` 81.6 s 是第二大项——减重从最贵的单脚本开始
  - 证据（待核）：替换点三处：等 `.settings-button` 出现（两次）、等 `.settings-panel` 出现；删掉一处已被 `waitFor` 覆盖的 1.6 s 空等
- **Round 1815**：`tests` 挂了 6778 s 的**机制性原因**：同一工作区可并行跑多个 gate，抢 e2e 端口, fix, accepted
  - 证据：验收补记：`scripts/dev.sh` 的 `GATE_LOCK` 两态；整仓 `cargo test --workspace` 2m25.7s 通过（无竞争）
  - 证据：验收：无竞争时整仓测试 **2m25.7s 通过**（`cargo test --workspace --quiet`，未复现挂起 → 说明是**竞争**而非某条用例死等）；
  - 证据（待核）：一、**「端口被占用」不是症状**：另一个 gate 占着 4173/8808/9333 时，本 run 只是**等一个永远不来的浏览器**——没有报错、没有输出

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 33% ↓，近 30 次最高 43%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-11 10:23，baseline was measured on Chrome/158.0.8127.108, this machine runs Chrome/159.0.8154.59）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `3a81576ef perf(e2e): wait for the panel, not for the clock`
- `ff79ea691 fix(gate): one gate at a time, because two of them wait on each other's ports`
- `9a2975006 fix(gate): a hung test stage becomes a red in fifteen minutes, not an afternoon`
- `593939737 docs(progress): record that the model endpoint itself is unstable, and what that changes`
- `403462584 fix(visual): a Chrome upgrade must not read as a regression`
- `a62e1643c ci(macos): the workflow was never triggered by the commits that fixed it`
- `66c0ba1bf ci(macos): the runner has no GNU timeout, and env cannot call a shell function`
- `3d1d0e5cd ci(windows): the row-count check was wrong, not the row count`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
