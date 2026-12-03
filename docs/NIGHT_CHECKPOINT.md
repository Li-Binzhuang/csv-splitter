# csvx 夜间检查点（2026-12-03 12:23）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1562**：自动化改造验收：5 连败 → 18 分钟 succeeded, infra, accepted
  - 证据：实测（`automation_runs`）：10:30 那轮 **10:30:07 → 10:48:07（18m00s）succeeded**，产出两个提交
  - 证据（待核）：对比改造前 5 轮 56–73 分钟全部 failed，**时长下降 3–4 倍且回到 succeeded**
  - 证据（待核）：待观察：12:30 那轮（revision 4 时间盒首轮）应仍在 40 分钟内且带提交
- **Round 1562**：区 KP 独立复核 + 修掉 main 上的红门禁：progress 里没脚本路径的 flag 被当成 CLI 选项, fix, accepted
  - 证据：实测（`automation_runs`）：10:30 那轮 **10:30:07 → 10:48:07（18m00s）succeeded**，产出两个提交
  - 证据（待核）：对比改造前 5 轮 56–73 分钟全部 failed，**时长下降 3–4 倍且回到 succeeded**
  - 证据（待核）：待观察：12:30 那轮（revision 4 时间盒首轮）应仍在 40 分钟内且带提交
- **Round 1561**：兜底自动化改造：40 分钟时间盒 + 小步勤提交 + 首尾各一次 push, infra, accepted
  - 证据：`cargo test/npm build/gate/E2E` 一律 `timeout` 包裹（gate 2400s、单测 600s），超时就跳过记一行
  - 证据：验收方式（待下几轮观察）：`automation_runs` 应出现「≤40 分钟、有 commit、有 push 尝试」的记录，连续两轮不再出现 1 小时后 TIMEOUT
  - 证据（待核）：问题（PM 核实）：兜底自动化 2026-12-02 夜间连跑 5 次全 failed，每次约 1 小时后 TIMEOUT——**20:37 到次日 10:24 一个提交都没有**

证据计数：可核查 4 条 / 待核 5 条
证据趋势：当前 56%，上次 33% ↑，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KQ 浮层抽屉的打开时焦点
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `65cf0a60 docs(aoci): index the round that unblocked the docs scan`
- `422e23e7 fix(gate): name the retry script so its --attempts is not read as a CSVX option`
- `9851f1e1 docs(aoci): index the automation reshape`
- `18011cc6 infra: bound each automation round to 40 minutes with small commits and early pushes`
- `be828130 docs(aoci): index the drawer focus trap`
- `912af303 feat(ui): the floating drawer keeps Tab inside instead of dropping it on the covered table`
- `d89e58f3 docs(aoci): index the retry protocol`
- `300e42dd infra: retry external steps instead of losing the round to one DNS blip`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
