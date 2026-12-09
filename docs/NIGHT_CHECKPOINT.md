# csvx 夜间检查点（2026-12-09 15:14）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1720**：macOS 的红点定位到本机新加的 `volume-baseline`；gate 再补一段「失败阶段自述」输出, fix, accepted
  - 证据：`bash -n scripts/gate.sh` 通过；用**合成日志**验证新输出：标记在第 4 行时，正确打印其上方 3 行（`volume_baseline bytes=… seconds=…` 与「偏离基线：」）
  - 证据：二、**立刻修的是可观测性**：`gate.sh` 之前只打 Rust 的错误行与整份日志尾部 5 行，而**脚本阶段的自述就在标记上方**——
  - 证据（待核）：验收：`gh run view 48245375853` → **`== stage volume-baseline failed after 16.4s ==`**（改进后的 gate 第一次点名到脚本阶段）；
- **Round 1719**：分卷对话框「按卷号跳转」；三条过时条目一并划掉, fix, accepted
  - 证据：验收：前端 `npm test` → **932/932 passed**（`exportparts.test.mjs` 23 条，新增 `a partAt lookup` 断言：`37→37`、`0/51→null`、`3.8→3`）；
  - 证据：真机（`walk_350b.mjs`，900,000 行 / 每卷 100,000 = **9 卷**）：对话框出现 **「共 9 卷；知道卷号可以直接跳：[7] [下载这一卷]」**
  - 证据（待核）：输入 `7` → **「第 7/9 卷 · 已交给浏览器下载：big-part7.csv」**；输入 `99` → **「没有第 99 卷——这张表一共 9 卷」**（越界不再静默）
- **Round 1718**：分卷打包的「重试」真机闭环：删表 → 失败 → 恢复 → 重试 → 文件落盘, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 4 条 / 待核 2 条
证据趋势：当前 33%，上次 25% ↑，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-09 14:21，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `08099789 fix(gate): print the failed stage's own output, not just compiler noise`
- `88458e79 docs: round 1719 — the stale roadmap items are closed with evidence`
- `93f812c4 feat(parts): jump to a volume by number when the list is long`
- `bb4e5bf3 test(ui): the pack retry walked end to end`
- `47d9a3f2 docs: round 1717 names the suite, per the warning the generator just added`
- `87e78cad docs: round 1717 — the pack failure retries from where it stopped`
- `d3aa3de4 feat(ui): a refused pack offers 重试, and the retry resumes`
- `22989238 docs: round 1716 — the bare-number warning lands at write time`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
