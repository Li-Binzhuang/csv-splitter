# csvx 夜间检查点（2026-12-02 20:45）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1556**：区 KK 小屏实测：对话框不许长到窗外, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **9/9**（新增一条「对话框不得超出窗口」）、前端全套 **767/767**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 220.3s，`ui-visual ok (12.8s)`）
  - 证据（待核）：**683×400**（≈1024×600 开 150% 缩放）帮助 `15→385`、删行确认 `99→301`、分卷导出 `82→319`，按钮全部可点（`unreachable: []`）
- **Round 1555**：区 IQ 分卷导出收口：选列 + 一键打包 + 进度 + 单卷重试, feat, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **10/10**（新增 3 条：选列→`columns=`、批量计数不重复、失败只重试该卷且不清空已完成）
  - 证据：前端全套 **766/766**、`check_notice_e2e` **4/4**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 234.3s）
  - 证据（待核）：② **打包下载**：`全部下载（按序）` 一个按钮串行交付全部卷（每卷一次 fetch + 隐藏链接触发 + 250ms 间隔），不再点 50 次
- **Round 1554**：区 KJ 搜索框跟着标题一起固定, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **8/8**（新增搜索框位置的断言）、前端全套 **763/763**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 236.5s）
  - 证据（待核）：此时输入「撤销」仍能过滤——快捷键表 0 条、按钮表剩 `撤销删除`

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 25% ↑，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KM 侧边抽屉的小屏行为
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `eaf540d2 docs(aoci): index the split export batch`
- `0a254d20 feat(export): split export gains column choice, one-click delivery, progress and per-volume retry`
- `88d4bd70 docs(aoci): index the pinned help search`
- `5bfb6a2a fix(ui): the help search stays put while the list scrolls`
- `b2b43cb2 docs(aoci): index the help scroll structure`
- `37d0f8ac fix(ui): the help sheet scrolls inside itself and keeps its title`
- `63dfca36 docs(aoci): index the guard self-description`
- `f5f4496d feat(ui): the help names the actions that ask before they act`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
