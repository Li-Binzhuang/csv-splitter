# csvx 夜间检查点（2026-12-02 19:30）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1546**：区 KB 卡住的空表上，直接给一个进帮助的门, feat, accepted
  - 证据：验收：`emptysheet.test.mjs` **6/6**（新增一条：每种空状态的搜索词在帮助里必须真能搜到东西）、`helptips.test.mjs` **3/3**
  - 证据：前端全套 **739/739**、`check_notice_e2e` **4/4**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 227.6s）
  - 证据（待核）：痛点：帮助只在有人主动按 `?` 时才出现——而「只有表头没有数据」「筛选 0 行」「读不出表头」正是新人最容易卡住的三屏
- **Round 1545**：区 KA 帮助里补上「界面上这几个按钮」, feat, accepted
  - 证据：验收：`frontend/tests/helptips.test.mjs` **3/3**、前端全套 **738/738**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 219.4s）
  - 证据（待核）：`Ctrl+K`/`?` 等 15 条快捷键仍在
- **Round 1544**：区 JZ 回放能活过一次刷新，跨表会明确拒绝, feat, accepted
  - 证据：验收：`frontend/tests/replaypersist.test.mjs` **4/4**、`ui-language` **4/4**、前端全套 **735/735**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 222.6s）
  - 证据（待核）：刷新页面后「最近：筛选 city=Puebla」与`恢复这次筛选`按钮都还在（orders.csv 上同样复现，4,038 行）

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 33% →，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KC 导出的边界情形
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `b2d7e30f feat(ui): a stuck empty table now opens the help that answers it`
- `43d7e216 docs(aoci): index the help tips`
- `1f29f8d4 feat(ui): the help now explains the buttons, not just the keys`
- `5c106343 docs(aoci): index replay persistence`
- `c0c08adc feat(ui): a saved filter can be replayed after a reload, and refuses across sheets`
- `55f28e71 docs(aoci): index the replay rules`
- `c09f5575 feat(ui): a filter in the activity bar can be brought back with one click`
- `13893ab3 docs(aoci): index the withdrawal mark`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
