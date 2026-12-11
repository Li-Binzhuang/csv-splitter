# csvx 夜间检查点（2026-12-11 10:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1815**：`tests` 挂了 6778 s 的**机制性原因**：同一工作区可并行跑多个 gate，抢 e2e 端口, fix, accepted
  - 证据：验收：无竞争时整仓测试 **2m25.7s 通过**（`cargo test --workspace --quiet`，未复现挂起 → 说明是**竞争**而非某条用例死等）；
  - 证据（待核）：一、**「端口被占用」不是症状**：另一个 gate 占着 4173/8808/9333 时，本 run 只是**等一个永远不来的浏览器**——没有报错、没有输出
  - 证据（待核）：三、**测试本身没问题**（145 s 通过），所以**不要去改测试**——改的是「让两次 gate 不能同时跑」
- **Round 1814**：`tests` 曾跑 **6778 s** 无结果——给门禁阶段加看门狗, fix, accepted
  - 证据：验收：本地实测 `gate_timeout 5 sleep 10` → **5.0 s 返回、退出码 124**；`gate_timeout 5 true` → **退出码 0**；
  - 证据（待核）：一、**这是今天的教训落成机制**：113 分钟的挂起说明**没有超时的阶段等于没有红**
  - 证据（待核）：三、**下一步（未做）**：定位具体是哪条用例等待；先在 单线程模式（cargo 的 tests 线程参数） 下跑单包，比整仓快
- **Round 1813**：视觉基线绑死浏览器版本 ⇒ **Chrome 一升级必红**：改成「版本不符 → skip 并说明」, fix, accepted
  - 证据：验收：`python3 scripts/lib/visual_stamp.py --self-test` → **`visual_stamp_self_test=ok`**（5 条断言，含 `verdict()` 三态）；
  - 证据（待核）：**同版本场景**（基线与本机都是 159）→ **`2/2 visual checks passed` / `visual: ok`**；跳过事件写入 `${TMPDIR}/csvx-gate-skips.json`（实测有两条 `ui-visual` 记录）
  - 证据（待核）：二、**判据前移**：原来要起 Chrome、建静态站、跑 90 秒才由 E2E 用退出码 3 说「另一个渲染器」；现在**在测量之前**就问一次版本

证据计数：可核查 3 条 / 待核 6 条
证据趋势：当前 67%，上次 38% ↑，近 30 次最高 67%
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

- `9a2975006 fix(gate): a hung test stage becomes a red in fifteen minutes, not an afternoon`
- `593939737 docs(progress): record that the model endpoint itself is unstable, and what that changes`
- `403462584 fix(visual): a Chrome upgrade must not read as a regression`
- `a62e1643c ci(macos): the workflow was never triggered by the commits that fixed it`
- `66c0ba1bf ci(macos): the runner has no GNU timeout, and env cannot call a shell function`
- `3d1d0e5cd ci(windows): the row-count check was wrong, not the row count`
- `6c58ad9b1 feat(preview): when rows do not line up with the header, say so in words`
- `cd0a1aa1e fix(sql): a row wider than the header panicked when printing, and Windows CI said so`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
