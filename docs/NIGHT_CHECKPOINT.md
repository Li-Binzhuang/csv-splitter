# csvx 夜间检查点（2026-12-03 12:28）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1563**：区 KQ 打开浮层抽屉时把键盘交给它，关闭再还回去, feat, accepted
  - 证据：验收：`frontend/tests/focustrap.test.mjs` **6/6**、前端全套 **780/780**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（见下轮实测
- **Round 1562**：自动化改造验收：5 连败 → 18 分钟 succeeded, infra, accepted
  - 证据：实测（`automation_runs`）：10:30 那轮 **10:30:07 → 10:48:07（18m00s）succeeded**，产出两个提交
  - 证据（待核）：对比改造前 5 轮 56–73 分钟全部 failed，**时长下降 3–4 倍且回到 succeeded**
  - 证据（待核）：待观察：12:30 那轮（revision 4 时间盒首轮）应仍在 40 分钟内且带提交
- **Round 1562**：区 KP 独立复核 + 修掉 main 上的红门禁：progress 里没脚本路径的 flag 被当成 CLI 选项, fix, accepted
  - 证据：实测（`automation_runs`）：10:30 那轮 **10:30:07 → 10:48:07（18m00s）succeeded**，产出两个提交
  - 证据（待核）：对比改造前 5 轮 56–73 分钟全部 failed，**时长下降 3–4 倍且回到 succeeded**
  - 证据（待核）：待观察：12:30 那轮（revision 4 时间盒首轮）应仍在 40 分钟内且带提交

证据计数：可核查 4 条 / 待核 4 条
证据趋势：当前 50%，上次 56% ↓，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KR 抽屉里「关闭」按钮的位置
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `d7a658b9 feat(ui): opening the floating drawer takes focus, closing gives it back`
- `65cf0a60 docs(aoci): index the round that unblocked the docs scan`
- `422e23e7 fix(gate): name the retry script so its --attempts is not read as a CSVX option`
- `9851f1e1 docs(aoci): index the automation reshape`
- `18011cc6 infra: bound each automation round to 40 minutes with small commits and early pushes`
- `be828130 docs(aoci): index the drawer focus trap`
- `912af303 feat(ui): the floating drawer keeps Tab inside instead of dropping it on the covered table`
- `d89e58f3 docs(aoci): index the retry protocol`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
