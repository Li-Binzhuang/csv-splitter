# csvx 夜间检查点（2026-12-03 10:38）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1561**：兜底自动化改造：40 分钟时间盒 + 小步勤提交 + 首尾各一次 push, infra, accepted
  - 证据：`cargo test/npm build/gate/E2E` 一律 `timeout` 包裹（gate 2400s、单测 600s），超时就跳过记一行
  - 证据：验收方式（待下几轮观察）：`automation_runs` 应出现「≤40 分钟、有 commit、有 push 尝试」的记录，连续两轮不再出现 1 小时后 TIMEOUT
  - 证据（待核）：问题（PM 核实）：兜底自动化 2026-12-02 夜间连跑 5 次全 failed，每次约 1 小时后 TIMEOUT——**20:37 到次日 10:24 一个提交都没有**
- **Round 1560**：区 KP 浮层抽屉里的键盘：Tab 不再跑到被遮住的表格上, feat, accepted
  - 证据：验收：`frontend/tests/focustrap.test.mjs` **5/5**、前端全套 **779/779**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 212.1s）
  - 证据（待核）：实测（683×400，统计面板）：抽屉里 **21 个可聚焦控件**
- **Round 1559**：区 KO 抽屉里那张宽表，先告诉它有 536 像素在框外, feat, accepted
  - 证据：验收：`frontend/tests/scrollcue.test.mjs` **9/9**（新增 sideScrollHint）、前端全套 **774/774**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 222.6s，`ui-visual ok (12.8s)`）
  - 证据（待核）：输出 `右侧还有更多列，向右滚动可查看（这张表还有 536 像素在框外）`

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 25% ↑，近 30 次最高 33%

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

- `18011cc6 infra: bound each automation round to 40 minutes with small commits and early pushes`
- `be828130 docs(aoci): index the drawer focus trap`
- `912af303 feat(ui): the floating drawer keeps Tab inside instead of dropping it on the covered table`
- `d89e58f3 docs(aoci): index the retry protocol`
- `300e42dd infra: retry external steps instead of losing the round to one DNS blip`
- `156716a8 docs(aoci): index the side-scroll hint`
- `c511fa8e feat(ui): a wide table in the drawer says how much is scrolled out of view`
- `20230c59 docs(aoci): index the floating drawer exit`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
