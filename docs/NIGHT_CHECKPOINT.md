# csvx 夜间检查点（2026-12-02 17:47）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1532**：区 JN 空目录不再是一条死路, fix, accepted
  - 证据：验收：`frontend/tests/firstscreen.test.mjs` **4/4**、前端全套 **685/685**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 208.1s，`ui-visual ok (12.8s)`）
- **Round 1531**：区 JM 命令面板给了一个看得见的入口, feat, accepted
  - 证据：验收：`frontend/tests/commandpalette.test.mjs` **11/11**（新增"面板能搜到每一条菜单命令，且菜单里有入口"）
  - 证据：`frontend/tests/menus.test.mjs` 新增一条省略号断言、前端全套 **681/681**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 238.9s，`ui-e2e ok (17.9s)`）
- **Round 1530**：区 JL 帮助浮层说的和键盘实际做的不一致, fix, accepted
  - 证据：验收：`frontend/tests/shortcuts.test.mjs` **6/6**、`ui-language.test.mjs` **4/4**、前端全套 **679/679**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 221.7s，`ui-e2e ok (17.8s)`）
  - 证据（待核）：已按实测改写，并补上 `双击` 一行（15 条 → 仍 15 条

证据计数：可核查 7 条 / 待核 1 条
证据趋势：当前 12%，上次 22% ↓，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JO 设置面板的分组
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `8679439f docs(aoci): index the palette entry`
- `06ed574e feat(ui): the command palette gets a door, not just a shortcut`
- `329d6b7e docs(aoci): index the measured help text`
- `595cbddb fix(ui): the keyboard help now says what the grid actually does`
- `db56066e docs(aoci): index the shared dialog keyboard contract`
- `34841fe7 feat(ui): every dialog closes on Escape and keeps focus inside`
- `d1a55879 docs(aoci): index the cell menu rules`
- `caa2ca7e fix(ui): the cell menu says why an action is unavailable, and can copy a whole row`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
