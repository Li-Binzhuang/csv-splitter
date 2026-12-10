# csvx 夜间检查点（2026-12-10 23:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1812**：macOS gate **根本没被触发**: 只改 `scripts/**` 的两次提交落在路径过滤之外, ci, accepted
  - 证据：新增 `scripts/check_workflow_paths.py` → **`workflow_paths_self_test=ok`**（3 条）与 **`workflow_paths=ok`**；
  - 证据：二、**过滤条件按「这个 job 实际执行什么」来定**：`macos.yml` 跑 gate（含 e2e 脚本）→ 加 `scripts/**`、`frontend/scripts/**`、`frontend/tests/**`；
- **Round 1811**：macOS gate 红的原因：runner 上**没有 GNU `timeout`**——`env: timeout: No such file or directory`, ci, accepted
  - 证据：修好后 `bash scripts/check_ui_e2e.sh` → **exit=0 / `ui-e2e: ok`**、11 段全绿（first-run 3s · names 7s · freeze 8s · values 7s · focus 8s）；
  - 证据：`python3 scripts/check_e2e_wiring.py --self-test` → **`e2e_wiring_self_test=ok`**（新增两条断言），主检查 **`e2e_wiring=ok scripts=27 wired=15 exempt=12`**
- **Round 1810**：Windows 红了三次的**第二个原因是我自己写的断言**: `$preview -notmatch` 作用在数组上, ci, accepted
  - 证据：验收：`.github/workflows/windows.yml` 的三次失败 run（48515760855 / 48531452606 / 48546521415）都报 **`preview printed no row count`**，且其中一次日志里**有数据行**；`scripts/check_e2e_wiring.py` 与 `frontend/scripts/check_pivo…

证据计数：可核查 5 条 / 待核 0 条
证据趋势：当前 0%，上次 33% ↓，近 30 次最高 43%
跳过（最近 2 天）：ui-visual ×4（最近 2026-12-10 22:28，baseline is from another renderer）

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

- `66c0ba1bf ci(macos): the runner has no GNU timeout, and env cannot call a shell function`
- `3d1d0e5cd ci(windows): the row-count check was wrong, not the row count`
- `6c58ad9b1 feat(preview): when rows do not line up with the header, say so in words`
- `cd0a1aa1e fix(sql): a row wider than the header panicked when printing, and Windows CI said so`
- `641ede5f6 ci(progress): the handover block was growing, and three older debts were behind it`
- `8bd88e6b3 ci(windows): serve a frontend there and open it, because paths are the thing we cannot test here`
- `f117f2d77 test(first-run): the day-after path is 0 or 1 click, measured in a browser`
- `fc7182bab fix(first-run): the sample displaced the folder choice, and the panel left the caret behind`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
