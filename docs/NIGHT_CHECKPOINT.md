# csvx 夜间检查点（2026-12-02 18:49）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1540**：区 JV 提示条什么时候该消失：带撤销的留下，普通的一句话 4 秒后走, feat, accepted
  - 证据：验收：`frontend/tests/noticetime.test.mjs` **5/5**、前端全套 **718/718**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 209.8s）
  - 证据（待核）：改前：提示条只有一条固定 4 秒定时器，于是**带撤销按钮的那条也会被清掉**——上一轮刚做完的撤销按钮，4 秒后连同提示一起消失
- **Round 1539**：区 JU 说了「可以撤销」，就把撤销按钮放在提示条里, feat, accepted
  - 证据：验收：`frontend/tests/undoaction.test.mjs` **4/4**、`rowops.test.mjs` **3/3**（改成中文断言）、前端全套 **713/713**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 208.2s，`ui-visual ok (12.8s)`）
  - 证据（待核）：改后：`afterWrite(message, subject)` 带出撤销类型，提示条直接给按钮：`删除第 3 行 · 1 处改动，20120 → 20119 行——点「撤销删除」可以恢复刚才删掉的那一行` + `撤销删除`
- **Round 1538**：区 JT 危险操作统一「先问一句，并说清能不能找回」, feat, accepted
  - 证据：验收：`frontend/tests/danger.test.mjs` **3/3**、前端全套 **709/709**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 206.0s，`ui-visual ok (12.9s)`）
  - 证据（待核）：`删除行` 问「删除第 3 行（7 列的值一起没）？」并说明「会记进日志，可以用撤销恢复」

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 25% ↑，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JW 提示与「活动记录」的一致性
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `d60e3961 docs(aoci): index the notice-bar undo`
- `eb035100 feat(ui): the notice bar carries the undo it promises`
- `6389d0bd docs(aoci): index the danger prompts`
- `ba65e1e8 feat(ui): destructive clicks ask the same question everywhere`
- `249895e0 docs(aoci): index the chart delete guard`
- `b6b018f9 feat(ui): deleting a chart asks first and can be undone`
- `fa266d16 docs(aoci): index the chart pane`
- `cedb516c feat(ui): the chart strip folds away and trades height with the table`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
