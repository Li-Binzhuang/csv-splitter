# csvx 夜间检查点（2026-12-03 16:46）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1578**：区 LE 真实手势：触控板横扫能用，Shift+滚轮原来完全没用——已修, fix, accepted
  - 证据：验收：`frontend/tests/wheel.test.mjs` **4/4**（新增）、前端全套 **826/826**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（见下）
  - 证据（待核）：React 的 wheel 监听是 **passive**，`preventDefault` 被忽略
  - 证据（待核）：改成 `addEventListener("wheel", …, { passive: false })` 后才真正接管
- **Round 1577**：区 LD：大表横向跳转首帧 7/16/13ms，冻结列真钉住, test, accepted
  - 证据：验收：`frontend/scripts/check_jump_e2e.mjs`（`npm run test:jump`）**32/32 checks passed**、`npm test` **822/822**
  - 证据：五、**全量 `bash scripts/dev.sh gate` 跑了并绿**（`== gate passed ==`，26 段，`tests 179.5s`、`ui-e2e 17.2s`、`ui-visual ok`）
  - 证据：单跑 `cargo test -p csvx-cli --test docs` **25/25**
- **Round 1576**：区 LC 真实浏览器复验：大跳首帧 31–35ms、跳后零漂移、滚轮单调, accepted
  - 证据：验收：`frontend/scripts/check_jump_e2e.mjs`（npm script `test:jump`）**17/17 checks passed**
  - 证据：`frontend/tests/guards.test.mjs` **13/13**（既有）、前端全套 **822/822**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **237.1s**，`ui-visual ok 1.7s`）
  - 证据：在真实 Chrome（`scripts/check_jump_e2e.mjs` 起的 headless）+ 真实 `csvx serve` + 5,000,000 行 `big.csv` 上跑

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 22% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LF 横向滚动的边界提示
- [ ] 区 LW 拖到底也到不了表尾
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `28ba6dde docs: round 1577 gate is green; record the docs-contract catch`
- `d3fd4fb3 docs: keep chrome flags out of progress.md so the docs contract test stays green`
- `3be6dd0d docs: the wheel round, with before/after numbers`
- `a2e2c6ea feat(grid): Shift+wheel scrolls sideways, the way a mouse user expects`
- `aa4de5e7 docs: regenerate the night checkpoint at round 1577`
- `bc2c8e9a docs: round 1577 — horizontal jump 7/16/13 ms, LD accepted, LE queued`
- `ad216db8 test(e2e): measure the horizontal jump too (7/16/13 ms, frozen columns pinned)`
- `3a17ccd3 docs(aoci): index the jump probe's drift assertion`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
