# csvx 夜间检查点（2026-12-02 19:18）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1544**：区 JZ 回放能活过一次刷新，跨表会明确拒绝, feat, accepted
  - 证据：验收：`frontend/tests/replaypersist.test.mjs` **4/4**、`ui-language` **4/4**、前端全套 **735/735**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 222.6s）
  - 证据（待核）：刷新页面后「最近：筛选 city=Puebla」与`恢复这次筛选`按钮都还在（orders.csv 上同样复现，4,038 行）
- **Round 1543**：区 JY 活动记录能点回去：一条筛选一键重现, feat, accepted
  - 证据：验收：`frontend/tests/replay.test.mjs` **5/5**、前端全套 **731/731**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 224.8s）
  - 证据（待核）：浏览器实测：筛选 city=Puebla → 625,000 行
- **Round 1542**：区 JX 撤销之后，三处一起改口, feat, accepted
  - 证据：验收：`frontend/tests/withdrawn.test.mjs` **4/4**、前端全套 **726/726**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 226.5s）
  - 证据（待核）：改后：撤销时提示条写 `已撤销：删除第 3 行（−1 行，1 处改动） · 日志剩 0 条`

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 33% →，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KA 帮助与空状态里对「恢复这次筛选」的说明
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `c0c08adc feat(ui): a saved filter can be replayed after a reload, and refuses across sheets`
- `55f28e71 docs(aoci): index the replay rules`
- `c09f5575 feat(ui): a filter in the activity bar can be brought back with one click`
- `13893ab3 docs(aoci): index the withdrawal mark`
- `b11828bf feat(ui): undo now rewrites the notice and marks the history row`
- `be8889bb docs(aoci): index the write receipt`
- `fef02d36 fix(ui): one write now reports the same numbers in the notice, the log and the journal`
- `751f2933 docs(aoci): index the notice lifetime`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
