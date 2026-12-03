# csvx 夜间检查点（2026-12-03 14:35）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1575**：区 LB：冻结行行号正确，但揪出一个「拖滚动条后整张表跑飞」的严重 bug, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **13/13**、前端全套 **822/822**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **222.2s**，`ui-visual ok 1.3s`）
  - 证据：一、区 LB 本身（冻结 2 行，探针 `walk_lb12.mjs`）：滚到 5,000 / 179,849 / 10,520,500 px 时，冻结行始终是 **第 1、2 行**、首列值 0/1 不变
  - 证据（待核）：筛选前后冻结列 x 从 114/216 变 **118/220**（列宽来源变了，+4px）
- **Round 1574**：区 LA 纵向滚动 + 冻结行 + 分层：本来是对的，是我的量法错了, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **12/12**（新增分层守护）、前端全套 **820/820**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **211.1s**，`ui-visual ok 1.7s`）
  - 证据（待核）：实测（1000×700，冻结 2 行 + 首列）
- **Round 1573**：区 KZ 冻结列原来是「滚走」而不是「钉住」, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **12/12**、前端全套 **820/820**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **206.7s**，`ui-visual ok 1.7s`）
  - 证据：于是 sticky 等于"停在自然位置"，一滚就跟着走（探针 `walk_kz5.mjs`）：滚 293px 后 `id` 从 120 → **103**、`cust_no` 从 222 → **183**（各自漂 17/39px）
  - 证据：复测（探针 `walk_kz7.mjs`）：滚到 293px（到底）时 `id` 在 **124**、`cust_no` 在 **226**——与未滚动时（120/222）只差一个恒定的 4px（容器内边距）

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 44% ↓，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LW 拖到底也到不了表尾
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `45f772ee test(grid): measure the first paint after a big jump (11/34/30 ms) and file the scroll-height ceiling`
- `e814ac79 docs: record the frozen-row round and the anchoring bug`
- `4e815b26 fix(grid): stop the browser's scroll anchoring from dragging a virtualised sheet off screen`
- `235fffff feat(grid): a heavier rule marks where the frozen rows end`
- `5848c0fd docs(aoci): index the layer guard`
- `dcc47be3 docs: LA gate numbers`
- `4b21a9a8 test: pin the grid layer order that keeps a scrolled table readable`
- `84208dc0 docs(aoci): index the measured freeze offsets`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
