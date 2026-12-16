# csvx 夜间检查点（2026-12-16 16:09）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1870**：**状态栏那行自带「再看一遍」按钮：不看文档也知道下一步按什么**, feat, accepted
  - 证据：三、新增 Rust 回归 `a_blind_write_reports_the_value_it_replaced`（三态：覆盖旧值 / 同值 null / 带 expect 409）；`serve` **229 passed**、clippy 干净、docs 守卫 25
  - 证据：二、新 lib `stalejournal.ts`（**4 条测试**）：句子拼装、未知时间说「时间未知」而不是印 1970、两个选择的说明；**时间带秒**——
  - 证据：三、面板文案从「编辑会丢」改成「**转换会把编辑一起写进产物（原文件不动）**」——说的现在是事实，不是警告；`batchconvert` **13 passed**、前端 **1081**
- **Round 1869**：**收口确认：新概念配一句操作（看到 N 分钟前 → 按「再看一遍」）**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1868**：**收口：一页「用户可见变化」+ 接力块**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×1（最近 2026-12-16 13:35，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.60）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O41
- [ ] 区 O42
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `c479f3b46 docs(day): the new status-bar concept now comes with the action it asks for`
- `b1da70c20 docs(day): one page of what a user can actually see after today, and the next cue`
- `e83bc6a5d feat(ui): the footprint panel says when this listing was read back`
- `1f2046cdf feat(ui): 再看一遍 says it is reading, and cannot be pressed twice`
- `38e0e7a78 fix(ui): 再看一遍 now moves the clock the age column is measured against`
- `e0167a362 feat(ui): the status bar says how old the data on screen is`
- `778754a17 docs(concurrency): the two open questions now have numbers — never vs 110ms, and 58ms both ways`
- `a281bfcaf docs(progress): close the day that asked what happens after a user makes a mistake`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
