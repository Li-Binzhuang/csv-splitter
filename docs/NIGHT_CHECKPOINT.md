# csvx 夜间检查点（2026-12-02 17:13）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1528**：区 JJ 右键菜单：先纠正口径，再补「不能点的要说为什么」, fix, accepted
  - 证据：验收：`frontend/tests/cellmenu.test.mjs` **4/4**、前端全套 **677/677**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 219.2s，`ui-e2e ok (18.2s)`）
  - 证据（待核）：浏览器实测：有值单元格 11 项全可用
- **Round 1527**：区 JI 状态栏的行数变成可以去的地方, feat, accepted
  - 证据：验收：`frontend/tests/statusbar.test.mjs` **4/4**、前端全套 **673/673**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 221.7s，`ui-e2e ok (18.0s)`）
  - 证据（待核）：状态栏那行字里，行数是最像"地点"的一个：现在 `共 5,000,000 行` 是按钮，点一下直接跳到**最后一行**
- **Round 1526**：区 JH 长操作也有进行中文案，并清掉结果行里的英文, feat, accepted
  - 证据：验收：`frontend/tests/loadprogress.test.mjs` **6/6**、`frontend/tests/ui-language.test.mjs` **4/4**
  - 证据：前端全套 **669/669**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 232.2s）
  - 证据（待核）：① 长操作复用同一套时钟：`busyMessage(op, ms)`（export/write/gate）——`正在导出…` → `已经 2.5 秒` → `正在校验整张表（要扫完整张表），已 9 秒`

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 33% →，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JK 对话框的键盘可达性
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `caa2ca7e fix(ui): the cell menu says why an action is unavailable, and can copy a whole row`
- `797889d6 docs(aoci): index the clickable row count`
- `544a7bfb feat(ui): the row count is a place you can jump to`
- `02d59ffe docs(aoci): index the busy clock and result lines`
- `5d9d8771 feat(ui): long operations say how long they have been running`
- `5a513156 docs(aoci): index the loading message`
- `cea1989b feat(ui): a slow load says how long it has been going`
- `98eb94b5 docs(aoci): index the delimiter picker`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
