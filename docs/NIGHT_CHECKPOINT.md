# csvx 夜间检查点（2026-12-02 16:52）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1526**：区 JH 长操作也有进行中文案，并清掉结果行里的英文, feat, accepted
  - 证据：验收：`frontend/tests/loadprogress.test.mjs` **6/6**、`frontend/tests/ui-language.test.mjs` **4/4**
  - 证据：前端全套 **669/669**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 232.2s）
  - 证据（待核）：① 长操作复用同一套时钟：`busyMessage(op, ms)`（export/write/gate）——`正在导出…` → `已经 2.5 秒` → `正在校验整张表（要扫完整张表），已 9 秒`
- **Round 1525**：区 JG 大文件首屏的等待感, feat, accepted
  - 证据：验收：`frontend/tests/loadprogress.test.mjs` **5/5**、前端全套 **667/667**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 210.3s）
  - 证据（待核）：改前：加载时只有一句静止的「正在加载这张表…」，2 秒和 20 秒说的是同一句话
- **Round 1524**：区 JF 分隔符可以自己选, feat, accepted
  - 证据：验收：`frontend/tests/delimiter.test.mjs` **3/3**（还抓到一个真 bug：`trim()` 会把真正的 Tab 抹掉，导致「自动识别（现为制表符）」永远显示不出来）
  - 证据：前端全套 **662/662**、serve **204/204**（新增 sheet_honours_and_reports_its_delimiter）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 221.6s）

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 22% →，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JI 状态栏的可点击性
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `5a513156 docs(aoci): index the loading message`
- `cea1989b feat(ui): a slow load says how long it has been going`
- `98eb94b5 docs(aoci): index the delimiter picker`
- `72aa3bbb feat(ui): a semicolon file is no longer one tall column`
- `2276384b docs(aoci): index the empty states`
- `6cf7565c feat(ui): four kinds of empty no longer read as one`
- `bccc8370 docs(aoci): index the language sweep`
- `3781d1c2 fix(ui): the convert dialog and 14 stray buttons stop speaking English`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
