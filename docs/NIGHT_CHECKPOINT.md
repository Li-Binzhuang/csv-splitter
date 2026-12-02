# csvx 夜间检查点（2026-12-02 18:16）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1536**：区 JR 图表区能收起来、能拖高，且都记得住, feat, accepted
  - 证据：验收：`frontend/tests/chartpane.test.mjs` **4/4**、前端全套 **700/700**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 210.1s，`ui-visual ok (12.9s)`）
- **Round 1535**：区 JQ 抽屉到底还有多少没看到, feat, accepted
  - 证据：验收：`frontend/tests/scrollcue.test.mjs` **8/8**（新增 5 条竖向提示）、前端全套 **696/696**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 207.7s，`ui-visual ok (12.8s)`）
  - 证据（待核）：② 只监听 scroll 不够，面板一打开就已经超高，得在打开时补测一次（`useEffect` + 400ms 复查）
- **Round 1534**：区 JP 右侧抽屉可以拖宽并记住，顺手清掉面板里的英文, feat, accepted
  - 证据：验收：`frontend/tests/drawerwidth.test.mjs` **3/3**、前端全套 **691/691**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 210.7s，`ui-visual ok (12.8s)`）

证据计数：可核查 6 条 / 待核 1 条
证据趋势：当前 14%，上次 14% →，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JS 图表卡片的操作按钮
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `cedb516c feat(ui): the chart strip folds away and trades height with the table`
- `b9c94419 docs(aoci): index the drawer scroll cue`
- `c7f27ac5 feat(ui): the drawer says how much of it is still below the fold`
- `4c66079c docs(aoci): index the drawer width`
- `bd33ceb0 feat(ui): the side drawer can be dragged wider and remembers it`
- `d74d02af docs(aoci): index the settings groups`
- `ab1aa833 feat(ui): the settings panel says what each group is for`
- `5d7a6c74 docs(aoci): index the landing plan`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
