# csvx 夜间检查点（2026-12-03 10:46）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1562**：区 KP 独立复核 + 修掉 main 上的红门禁：progress 里没脚本路径的 flag 被当成 CLI 选项, fix, accepted
  - 证据：复核（自己重跑，不转述上一轮）：`cd frontend && npm test` **779/779**
  - 证据：`node scripts/check_drawerkeys_e2e.mjs`（683×400、统计面板）**6/6**——抽屉 `position: fixed`、宽 **420px**
  - 证据：修复（本轮 gate 第一次跑就红）：`crates/cli/tests/docs.rs` 的 `every_documented_flag_exists` 扫到 progress.md 里
- **Round 1561**：兜底自动化改造：40 分钟时间盒 + 小步勤提交 + 首尾各一次 push, infra, accepted
  - 证据：`cargo test/npm build/gate/E2E` 一律 `timeout` 包裹（gate 2400s、单测 600s），超时就跳过记一行
  - 证据：验收方式（待下几轮观察）：`automation_runs` 应出现「≤40 分钟、有 commit、有 push 尝试」的记录，连续两轮不再出现 1 小时后 TIMEOUT
  - 证据（待核）：问题（PM 核实）：兜底自动化 2026-12-02 夜间连跑 5 次全 failed，每次约 1 小时后 TIMEOUT——**20:37 到次日 10:24 一个提交都没有**
- **Round 1560**：区 KP 浮层抽屉里的键盘：Tab 不再跑到被遮住的表格上, feat, accepted
  - 证据：验收：`frontend/tests/focustrap.test.mjs` **5/5**、前端全套 **779/779**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 212.1s）
  - 证据（待核）：实测（683×400，统计面板）：抽屉里 **21 个可聚焦控件**

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 33% ↓，近 30 次最高 33%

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

- `9851f1e1 docs(aoci): index the automation reshape`
- `18011cc6 infra: bound each automation round to 40 minutes with small commits and early pushes`
- `be828130 docs(aoci): index the drawer focus trap`
- `912af303 feat(ui): the floating drawer keeps Tab inside instead of dropping it on the covered table`
- `d89e58f3 docs(aoci): index the retry protocol`
- `300e42dd infra: retry external steps instead of losing the round to one DNS blip`
- `156716a8 docs(aoci): index the side-scroll hint`
- `c511fa8e feat(ui): a wide table in the drawer says how much is scrolled out of view`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
