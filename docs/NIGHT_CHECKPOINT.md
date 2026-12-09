# csvx 夜间检查点（2026-12-09 15:19）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1721**：`volume-baseline` 改成「只有翻倍才算回归」+ 记录平台；gate 复跑通过, fix, accepted
  - 证据：验收：`python3 scripts/check_volume_baseline.py --self-test` → **`volume_baseline_self_test=ok`**（新增两条：3× 慢通过 / 4.5s vs 基线 2.0s 报错）；
  - 证据：随后实测 **`volume_baseline … seconds=5.245`**（带内）；`bash scripts/dev.sh gate` → **`== volume-baseline ok (7.0s) ==`**、整轮 **`== gate passed ==`**
  - 证据（待核）：一、**上一轮 macOS 为什么红**：同一夹具、同样字节数（35,128,494）、同样 10 个成员，**只是 runner 打包慢 2–3 倍**——基线带着「这台机器」的假设
- **Round 1720**：macOS 的红点定位到本机新加的 `volume-baseline`；gate 再补一段「失败阶段自述」输出, fix, accepted
  - 证据：`bash -n scripts/gate.sh` 通过；用**合成日志**验证新输出：标记在第 4 行时，正确打印其上方 3 行（`volume_baseline bytes=… seconds=…` 与「偏离基线：」）
  - 证据：二、**立刻修的是可观测性**：`gate.sh` 之前只打 Rust 的错误行与整份日志尾部 5 行，而**脚本阶段的自述就在标记上方**——
  - 证据（待核）：验收：`gh run view 48245375853` → **`== stage volume-baseline failed after 16.4s ==`**（改进后的 gate 第一次点名到脚本阶段）；
- **Round 1719**：分卷对话框「按卷号跳转」；三条过时条目一并划掉, fix, accepted
  - 证据：验收：前端 `npm test` → **932/932 passed**（`exportparts.test.mjs` 23 条，新增 `a partAt lookup` 断言：`37→37`、`0/51→null`、`3.8→3`）；
  - 证据：真机（`walk_350b.mjs`，900,000 行 / 每卷 100,000 = **9 卷**）：对话框出现 **「共 9 卷；知道卷号可以直接跳：[7] [下载这一卷]」**
  - 证据（待核）：输入 `7` → **「第 7/9 卷 · 已交给浏览器下载：big-part7.csv」**；输入 `99` → **「没有第 99 卷——这张表一共 9 卷」**（越界不再静默）

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 33% →，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×8（最近 2026-12-09 15:18，baseline is from another renderer）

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

- `7d7aaaee fix(baseline): only a doubling counts as a time regression, and say which machine`
- `08099789 fix(gate): print the failed stage's own output, not just compiler noise`
- `88458e79 docs: round 1719 — the stale roadmap items are closed with evidence`
- `93f812c4 feat(parts): jump to a volume by number when the list is long`
- `bb4e5bf3 test(ui): the pack retry walked end to end`
- `47d9a3f2 docs: round 1717 names the suite, per the warning the generator just added`
- `87e78cad docs: round 1717 — the pack failure retries from where it stopped`
- `d3aa3de4 feat(ui): a refused pack offers 重试, and the retry resumes`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
