# csvx 夜间检查点（2026-12-02 17:53）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1533**：区 JO 设置面板分成三组，每组一句人话, feat, accepted
  - 证据：验收：`frontend/tests/settingsgroups.test.mjs` **3/3**、前端全套 **688/688**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 211.5s，`ui-visual ok (12.8s)`）
- **Round 1532**：区 JN 空目录不再是一条死路, fix, accepted
  - 证据：验收：`frontend/tests/firstscreen.test.mjs` **4/4**、前端全套 **685/685**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 208.1s，`ui-visual ok (12.8s)`）
- **Round 1531**：区 JM 命令面板给了一个看得见的入口, feat, accepted
  - 证据：验收：`frontend/tests/commandpalette.test.mjs` **11/11**（新增"面板能搜到每一条菜单命令，且菜单里有入口"）
  - 证据：`frontend/tests/menus.test.mjs` 新增一条省略号断言、前端全套 **681/681**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 238.9s，`ui-e2e ok (17.9s)`）

证据计数：可核查 7 条 / 待核 0 条
证据趋势：当前 0%，上次 12% ↓，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JP 侧边抽屉的宽度与可调
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `5d7a6c74 docs(aoci): index the landing plan`
- `111ad4fb fix(ui): an empty folder offers the one button it was missing`
- `8679439f docs(aoci): index the palette entry`
- `06ed574e feat(ui): the command palette gets a door, not just a shortcut`
- `329d6b7e docs(aoci): index the measured help text`
- `595cbddb fix(ui): the keyboard help now says what the grid actually does`
- `db56066e docs(aoci): index the shared dialog keyboard contract`
- `34841fe7 feat(ui): every dialog closes on Escape and keeps focus inside`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
