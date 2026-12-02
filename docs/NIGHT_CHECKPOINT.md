# csvx 夜间检查点（2026-12-02 19:52）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1549**：区 KE 标签上写清楚这张表背后有什么, feat, accepted
  - 证据：验收：`frontend/tests/tabmarks.test.mjs` **5/5**、前端全套 **753/753**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 224.4s）
- **Round 1548**：区 KD 下载之后，告诉用户文件叫什么、去了哪, feat, accepted
  - 证据：验收：`frontend/tests/downloadnote.test.mjs` **4/4**、前端全套 **748/748**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 235.5s）
  - 证据（待核）：分卷时连卷号一起报：`第 1/50 卷 · 已交给浏览器下载：big-part1.csv——…`
- **Round 1547**：区 KC 导出的边界：0 行、分卷太多，都在点之前就说清, feat, accepted
  - 证据：验收：`frontend/tests/exportedges.test.mjs` **5/5**、前端全套 **744/744**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 224.9s）
  - 证据（待核）：所以 0 行不该说“导出失败”，而该说“导出的文件只有表头，没有数据”

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 33% ↓，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KF 关闭标签时的提醒
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `7fbc4b61 feat(ui): a tab now says whether it has a filter or unwritten edits`
- `55150fa9 docs(aoci): index the download notes`
- `0d96ab3a feat(ui): a download says which file it handed to the browser`
- `a726484e docs(aoci): index the export edges`
- `5177c4a8 feat(ui): export says what it will produce before the click`
- `a2fe6b16 docs(aoci): index the empty-state help door`
- `b2d7e30f feat(ui): a stuck empty table now opens the help that answers it`
- `43d7e216 docs(aoci): index the help tips`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
