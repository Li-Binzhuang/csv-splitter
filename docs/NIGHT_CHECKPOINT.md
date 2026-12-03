# csvx 夜间检查点（2026-12-03 13:40）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1573**：区 KZ 冻结列原来是「滚走」而不是「钉住」, fix, accepted
  - 证据：验收：前端全套 **820/820**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **206.7s**，`ui-visual ok 1.7s`）
  - 证据（待核）：于是 sticky 等于"停在自然位置"，一滚就跟着走：滚 293px 后 `id` 从 120 → **103**、`cust_no` 从 222 → **183**（各自漂 17/39px）
  - 证据（待核）：复测：滚到 293px（到底）时 `id` 在 **124**、`cust_no` 在 **226**——与未滚动时（120/222）只差一个恒定的 4px（容器内边距）
- **Round 1572**：区 KY 行高与冻结：两个都是坏的，一个改了没效果、一个根本没存, fix, accepted
  - 证据：验收：`frontend/tests/frozenstore.test.mjs` **4/4**、前端全套 **820/820**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **197.2s**，`ui-visual ok 1.6s`）
  - 证据（待核）：② **冻结行不持久**：点「冻结行（循环 1/2/3/5）」后 `csvx.view.v1` 仍是空，刷新即丢
- **Round 1571**：区 KX 列宽持久化实测 + 给存储加上限, feat, accepted
  - 证据：验收：`frontend/tests/resize.test.mjs` **6/6**（新增 2 条）、前端全套 **818/818**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **198.0s**，`ui-visual ok 1.7s`）
  - 证据（待核）：浏览器实测：预置 35 个 sheet 后拖一次 → 存下来 **30 条**、`old0..old5` 被丢、`big.csv` 在末尾、值为 180

证据计数：可核查 5 条 / 待核 4 条
证据趋势：当前 44%，上次 22% ↑，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LA 冻结列与纵向滚动的配合
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `18c5cf0b fix(grid): frozen columns are pinned at measured positions, not computed ones`
- `6de1c0fe docs(aoci): index the density and freeze fixes`
- `91bd59cf docs: KY gate numbers`
- `5e92aef8 fix(grid): compact rows actually shrink, and frozen rows are remembered`
- `b029e455 docs(aoci): index the width store cap`
- `368ad5d2 docs: KX gate numbers`
- `40ae4283 feat(grid): cap the stored column widths at 30 sheets`
- `095d712d docs(aoci): index the live-code audit`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
