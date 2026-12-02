# csvx 夜间检查点（2026-12-02 18:35）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1539**：区 JU 说了「可以撤销」，就把撤销按钮放在提示条里, feat, accepted
  - 证据：验收：`frontend/tests/undoaction.test.mjs` **4/4**、`rowops.test.mjs` **3/3**（改成中文断言）、前端全套 **713/713**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 208.2s，`ui-visual ok (12.8s)`）
  - 证据（待核）：改后：`afterWrite(message, subject)` 带出撤销类型，提示条直接给按钮：`删除第 3 行 · 1 处改动，20120 → 20119 行——点「撤销删除」可以恢复刚才删掉的那一行` + `撤销删除`
- **Round 1538**：区 JT 危险操作统一「先问一句，并说清能不能找回」, feat, accepted
  - 证据：验收：`frontend/tests/danger.test.mjs` **3/3**、前端全套 **709/709**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 206.0s，`ui-visual ok (12.9s)`）
  - 证据（待核）：`删除行` 问「删除第 3 行（7 列的值一起没）？」并说明「会记进日志，可以用撤销恢复」
- **Round 1537**：区 JS 删图表先问一句，删完还能放回原位, feat, accepted
  - 证据：验收：`frontend/tests/chartdelete.test.mjs` **6/6**、前端全套 **706/706**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 209.6s，`ui-visual ok (12.8s)`）

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 14% ↑，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JV 提示条的消失策略
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `6389d0bd docs(aoci): index the danger prompts`
- `ba65e1e8 feat(ui): destructive clicks ask the same question everywhere`
- `249895e0 docs(aoci): index the chart delete guard`
- `b6b018f9 feat(ui): deleting a chart asks first and can be undone`
- `fa266d16 docs(aoci): index the chart pane`
- `cedb516c feat(ui): the chart strip folds away and trades height with the table`
- `b9c94419 docs(aoci): index the drawer scroll cue`
- `c7f27ac5 feat(ui): the drawer says how much of it is still below the fold`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
