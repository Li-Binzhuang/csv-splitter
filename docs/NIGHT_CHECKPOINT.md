# csvx 夜间检查点（2026-12-03 16:59）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1580**：组队并行第一轮：视觉判据 IN 验收、路线图核实 8→3 关、后端 zip、前端 LW 纯函数层, feat, accepted
  - 证据：验收：前端全套 `npm test` **837/837**
  - 证据：`cargo test -p csvx-core --lib pack::` **1/1**
  - 证据：`no lib module is kept alive only by its own test` 会红）——已放到分支 `wip/lw-scrollmap`（提交 15342d1a）
- **Round 1579**：区 LF + 一次协作撞车：发现并撤掉我的重复实现, fix, accepted
  - 证据：验收：`frontend/tests/shortcuts.test.mjs` **7/7**（新增 Shift+滚轮 条目守护）、`frontend/tests/wheel.test.mjs` **4/4**、前端全套见下
  - 证据：（「Shift+滚轮 → 左右滚动（单键鼠标也能横向翻）」），并在 `shortcuts.test.mjs` 里加断言，防止将来被顺手删掉
  - 证据：本轮证据以 `guards.test.mjs` **12/13**（唯一红=上述）、`shortcuts.test.mjs` **7/7** 为准
- **Round 1578**：区 LE 真实手势：触控板横扫能用，Shift+滚轮原来完全没用——已修, fix, accepted
  - 证据：验收：`frontend/tests/wheel.test.mjs` **4/4**（新增）、前端全套 **826/826**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（见下）
  - 证据（待核）：React 的 wheel 监听是 **passive**，`preventDefault` 被忽略
  - 证据（待核）：改成 `addEventListener("wheel", …, { passive: false })` 后才真正接管

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 22% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LW 拖到底也到不了表尾
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 LX 分卷导出的类型有损
- [ ] 区 LY 分卷导出的 ZIP 入口
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**5**
- 工作区：有未提交改动

## 最近提交

- `f475d033 docs: round 1580 — team round: IN accepted, roadmap 8→3 closed, backend zip, LW parked`
- `14af32f9 feat(export): archive=zip packs the parts server-side, byte-exact (8.1s/69MB vs 110.9s/264MB)`
- `e17393dc docs: measure the unreachable tail before fixing it`
- `387c34eb feat(visual): tell drift apart from a real style change (IN), and file the team contract`
- `cfd67d5e docs: record the team contract and why AOCI waits`
- `98d36115 docs: the help round, and a note on where LW stands`
- `a0d110c8 feat(help): tell users that Shift+wheel scrolls sideways`
- `aaaae45f docs(aoci): index the wheel intent helper`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
