# csvx 夜间检查点（2026-12-03 16:51）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1579**：区 LF + 一次协作撞车：发现并撤掉我的重复实现, fix, accepted
  - 证据：验收：`frontend/tests/shortcuts.test.mjs` **7/7**（新增 Shift+滚轮 条目守护）、`frontend/tests/wheel.test.mjs` **4/4**、前端全套见下
  - 证据：（「Shift+滚轮 → 左右滚动（单键鼠标也能横向翻）」），并在 `shortcuts.test.mjs` 里加断言，防止将来被顺手删掉
  - 证据：本轮证据以 `guards.test.mjs` **12/13**（唯一红=上述）、`shortcuts.test.mjs` **7/7** 为准
- **Round 1578**：区 LE 真实手势：触控板横扫能用，Shift+滚轮原来完全没用——已修, fix, accepted
  - 证据：验收：`frontend/tests/wheel.test.mjs` **4/4**（新增）、前端全套 **826/826**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（见下）
  - 证据（待核）：React 的 wheel 监听是 **passive**，`preventDefault` 被忽略
  - 证据（待核）：改成 `addEventListener("wheel", …, { passive: false })` 后才真正接管
- **Round 1577**：区 LD：大表横向跳转首帧 7/16/13ms，冻结列真钉住, test, accepted
  - 证据：验收：`frontend/scripts/check_jump_e2e.mjs`（`npm run test:jump`）**32/32 checks passed**、`npm test` **822/822**
  - 证据：五、**全量 `bash scripts/dev.sh gate` 跑了并绿**（`== gate passed ==`，26 段，`tests 179.5s`、`ui-e2e 17.2s`、`ui-visual ok`）
  - 证据：单跑 `cargo test -p csvx-cli --test docs` **25/25**

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 22% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LW 拖到底也到不了表尾
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `a0d110c8 feat(help): tell users that Shift+wheel scrolls sideways`
- `aaaae45f docs(aoci): index the wheel intent helper`
- `28ba6dde docs: round 1577 gate is green; record the docs-contract catch`
- `d3fd4fb3 docs: keep chrome flags out of progress.md so the docs contract test stays green`
- `3be6dd0d docs: the wheel round, with before/after numbers`
- `a2e2c6ea feat(grid): Shift+wheel scrolls sideways, the way a mouse user expects`
- `aa4de5e7 docs: regenerate the night checkpoint at round 1577`
- `bc2c8e9a docs: round 1577 — horizontal jump 7/16/13 ms, LD accepted, LE queued`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
