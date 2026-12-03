# csvx 夜间检查点（2026-12-03 16:35）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1577**：区 LD：大表横向跳转首帧 7/16/13ms，冻结列真钉住, test, accepted
  - 证据：验收：`frontend/scripts/check_jump_e2e.mjs`（`npm run test:jump`）**32/32 checks passed**、`npm test` **822/822**
  - 证据：`src/` 零改动、`npm test` 822/822 已过
  - 证据（待核）：一、**横向首帧**（headless Chrome 158、1440×950、`wide.csv` 60 列 × 20,000 行、滚动区宽 6,948px、冻结 c01/c02）
- **Round 1576**：区 LC 真实浏览器复验：大跳首帧 31–35ms、跳后零漂移、滚轮单调, accepted
  - 证据：验收：`frontend/scripts/check_jump_e2e.mjs`（npm script `test:jump`）**17/17 checks passed**
  - 证据：`frontend/tests/guards.test.mjs` **13/13**（既有）、前端全套 **822/822**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **237.1s**，`ui-visual ok 1.7s`）
  - 证据：在真实 Chrome（`scripts/check_jump_e2e.mjs` 起的 headless）+ 真实 `csvx serve` + 5,000,000 行 `big.csv` 上跑
- **Round 1575**：区 LB：冻结行行号正确，但揪出一个「拖滚动条后整张表跑飞」的严重 bug, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **13/13**、前端全套 **822/822**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **222.2s**，`ui-visual ok 1.3s`）
  - 证据：一、区 LB 本身（冻结 2 行，探针 `walk_lb12.mjs`）：滚到 5,000 / 179,849 / 10,520,500 px 时，冻结行始终是 **第 1、2 行**、首列值 0/1 不变
  - 证据（待核）：筛选前后冻结列 x 从 114/216 变 **118/220**（列宽来源变了，+4px）

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 22% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LE 横向跳转的真实手势
- [ ] 区 LW 拖到底也到不了表尾
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：干净

## 最近提交

- `bc2c8e9a docs: round 1577 — horizontal jump 7/16/13 ms, LD accepted, LE queued`
- `ad216db8 test(e2e): measure the horizontal jump too (7/16/13 ms, frozen columns pinned)`
- `3a17ccd3 docs(aoci): index the jump probe's drift assertion`
- `d04d40f4 docs: the jump round with real-browser numbers`
- `e4c65cc6 docs: record round 1576 jump-at-scale reprobe and night evidence`
- `80b250f2 test(e2e): a big jump must not move the scrollbar afterwards`
- `1e37a2d2 docs(aoci): index the anchoring fix and the jump probe`
- `4620fe08 docs: LB gate numbers and the round record`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
