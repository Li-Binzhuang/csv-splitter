# csvx 夜间检查点（2026-12-02 21:05）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1559**：区 KO 抽屉里那张宽表，先告诉它有 536 像素在框外, feat, accepted
  - 证据：验收：`frontend/tests/scrollcue.test.mjs` **9/9**（新增 sideScrollHint）、前端全套 **774/774**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 222.6s，`ui-visual ok (12.8s)`）
  - 证据（待核）：输出 `右侧还有更多列，向右滚动可查看（这张表还有 536 像素在框外）`
- **Round 1558**：区 KN 浮层抽屉有了「出去的路」, feat, accepted
  - 证据：验收：`frontend/tests/overlayclose.test.mjs` **3/3**、前端全套 **773/773**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 210.8s，`ui-visual ok (12.8s)`）
- **Round 1557**：区 KM 窄屏时抽屉浮起来，不再把表格挤扁, feat, accepted
  - 证据：验收：`frontend/tests/drawerlayout.test.mjs` **3/3**、前端全套 **770/770**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 233.7s，`ui-visual ok (12.9s)`）
  - 证据（待核）：实测 **683×400**：开抽屉前后表格宽都是 **663px**（不再被挤），抽屉 `position: fixed`、`left 263 / right 683`、宽 **420px**（占视口 61%）

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 25% →，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KP 抽屉内搜索/筛选框的键盘行为
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `20230c59 docs(aoci): index the floating drawer exit`
- `19b6233c feat(ui): the floating drawer closes on scrim click or Escape, yielding to dialogs`
- `69f5fe75 docs(aoci): index the narrow-screen drawer`
- `7dd128c0 feat(ui): on narrow screens the drawer floats instead of squeezing the table`
- `65caf88e docs(aoci): index the small-screen dialog cap`
- `c922b0bf fix(ui): dialogs are capped to the window on small screens`
- `eaf540d2 docs(aoci): index the split export batch`
- `0a254d20 feat(export): split export gains column choice, one-click delivery, progress and per-volume retry`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
