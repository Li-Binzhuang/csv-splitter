# csvx 夜间检查点（2026-12-11 10:24）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1813**：视觉基线绑死浏览器版本 ⇒ **Chrome 一升级必红**：改成「版本不符 → skip 并说明」, fix, accepted
  - 证据：验收：`python3 scripts/lib/visual_stamp.py --self-test` → **`visual_stamp_self_test=ok`**（5 条断言，含 `verdict()` 三态）；
  - 证据（待核）：**同版本场景**（基线与本机都是 159）→ **`2/2 visual checks passed` / `visual: ok`**；跳过事件写入 `${TMPDIR}/csvx-gate-skips.json`（实测有两条 `ui-visual` 记录）
  - 证据（待核）：二、**判据前移**：原来要起 Chrome、建静态站、跑 90 秒才由 E2E 用退出码 3 说「另一个渲染器」；现在**在测量之前**就问一次版本
- **Round 1812**：macOS gate **根本没被触发**: 只改 `scripts/**` 的两次提交落在路径过滤之外, ci, accepted
  - 证据：新增 `scripts/check_workflow_paths.py` → **`workflow_paths_self_test=ok`**（3 条）与 **`workflow_paths=ok`**；
  - 证据：二、**过滤条件按「这个 job 实际执行什么」来定**：`macos.yml` 跑 gate（含 e2e 脚本）→ 加 `scripts/**`、`frontend/scripts/**`、`frontend/tests/**`；
- **Round 1811**：macOS gate 红的原因：runner 上**没有 GNU `timeout`**——`env: timeout: No such file or directory`, ci, accepted
  - 证据：修好后 `bash scripts/check_ui_e2e.sh` → **exit=0 / `ui-e2e: ok`**、11 段全绿（first-run 3s · names 7s · freeze 8s · values 7s · focus 8s）；
  - 证据：`python3 scripts/check_e2e_wiring.py --self-test` → **`e2e_wiring_self_test=ok`**（新增两条断言），主检查 **`e2e_wiring=ok scripts=27 wired=15 exempt=12`**

证据计数：可核查 5 条 / 待核 2 条
证据趋势：当前 29%，上次 0% ↑，近 30 次最高 43%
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

- `a62e1643c ci(macos): the workflow was never triggered by the commits that fixed it`
- `66c0ba1bf ci(macos): the runner has no GNU timeout, and env cannot call a shell function`
- `3d1d0e5cd ci(windows): the row-count check was wrong, not the row count`
- `6c58ad9b1 feat(preview): when rows do not line up with the header, say so in words`
- `cd0a1aa1e fix(sql): a row wider than the header panicked when printing, and Windows CI said so`
- `641ede5f6 ci(progress): the handover block was growing, and three older debts were behind it`
- `8bd88e6b3 ci(windows): serve a frontend there and open it, because paths are the thing we cannot test here`
- `f117f2d77 test(first-run): the day-after path is 0 or 1 click, measured in a browser`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
