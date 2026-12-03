# csvx 夜间检查点（2026-12-03 17:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1581**：区 LG + AOCI 收口尝试：键盘连续性 OK，cognition 撞到并发写, accepted
  - 证据：验收：`frontend/tests/shortcuts.test.mjs` **7/7**、`frontend/tests/scrollmap.test.mjs` **6/6**、前端全套见上轮 **843/843**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **242.9s**，`ui-e2e ok 17.3s`、`ui-visual ok 12.5s`）
  - 证据：杀掉端口占用并 `e2e_stack down` 后 `ui-e2e ok 17.3s`、全量通过
- **Round 1580**：组队并行第一轮：视觉判据 IN 验收、路线图核实 8→3 关、后端 zip、前端 LW 纯函数层, feat, accepted
  - 证据：验收：`frontend/tests/scrollmap.test.mjs` **6/6**（新增）、前端全套 **843/843**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-e2e ok 16.4s`、`ui-visual ok 1…
  - 证据：首次跑 gate 时 `ui-e2e` 超时（「timeout waiting for export status」）——那是**栈被占**（我自己 8808/9333 的探针栈和 `e2e_stack.mjs up` 撞了），单独重跑 `bash scripts/check_ui_e2e.sh` 即 `ui-e2e…
  - 证据：一、**修前基线**（我自己生成 3,000,000 行 `huge.csv`，探针 `walk_huge.mjs`，真实 Chrome + 真实 `csvx serve`）
- **Round 1580**：区 LW：500 万行终于拖得到底, fix, accepted
  - 证据：验收：`frontend/tests/scrollmap.test.mjs` **6/6**（新增）、前端全套 **843/843**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-e2e ok 16.4s`、`ui-visual ok 1…
  - 证据：首次跑 gate 时 `ui-e2e` 超时（「timeout waiting for export status」）——那是**栈被占**（我自己 8808/9333 的探针栈和 `e2e_stack.mjs up` 撞了），单独重跑 `bash scripts/check_ui_e2e.sh` 即 `ui-e2e…
  - 证据：一、**修前基线**（我自己生成 3,000,000 行 `huge.csv`，探针 `walk_huge.mjs`，真实 Chrome + 真实 `csvx serve`）

证据计数：可核查 9 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LH 压缩滚动的边界
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 LX 分卷导出的类型有损
- [ ] 区 LY 分卷导出的 ZIP 入口
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `b3a56095 fix(gate): visual stage passes its own CDP port and starts Chrome with no-sandbox`
- `227754b8 docs: say why the cognition batch waits for the rust diff`
- `095f2370 docs: close LW with before/after numbers`
- `ee64b6cc docs: round 1580 gate is green; record the two gate catches`
- `5eeb25b8 fix(gate): the visual stage owns its Chrome and baseline, so 9333 leftovers cannot fake a regression`
- `69581c91 feat(grid): a five-million-row sheet is reachable to its last row`
- `a9a65977 test(visual): rebase the baseline to the current grid build (JS-driven pixel change, CSS unchanged)`
- `ba638d99 docs: keep flag-looking tokens out of the docs (contract test) and refresh the checkpoint`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
