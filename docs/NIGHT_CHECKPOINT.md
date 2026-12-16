# csvx 夜间检查点（2026-12-16 17:12）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1873**：**收工门禁：两次红都不是代码问题（checkpoint 陈旧 / e2e 偶发），补跑后 gate passed**, chore, accepted
  - 证据：二、第二次红在 **`ui-e2e / first-run`**（`waitFor('.dialog')` 超时、无 FAIL 行）；**单独跑该阶段 `6/6 first-run checks passed`、`ui-e2e: ok`** ——
  - 证据：判定为**并行阶段下的偶发时序问题**（不是代码回归），第三次全量 **`gate passed`**（`tests` 124.9 s、`ui-e2e` 69.5 s）
  - 证据：三、新增 Rust 回归 `a_blind_write_reports_the_value_it_replaced`（三态：覆盖旧值 / 同值 null / 带 expect 409）；`serve` **229 passed**、clippy 干净、docs 守卫 25
- **Round 1872**：**列宽这件事写成了「分位数 + 上限」，并写清两条被否的做法**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1871**：**「导出的 xlsx 打开是什么样」实测：三合格、一缺陷（没有列宽）**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×2（最近 2026-12-16 17:12，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `51c104743 feat(ui): the read line says how long it has been sitting there`
- `1a81618d7 docs(xlsx): column widths by quantile rather than by guess, and the two rejected shapes`
- `4325c8033 docs(xlsx): what the exported workbook looks like when it opens, read from its own XML`
- `d30440f03 feat(ui): the age line carries the button it tells you to press`
- `c479f3b46 docs(day): the new status-bar concept now comes with the action it asks for`
- `b1da70c20 docs(day): one page of what a user can actually see after today, and the next cue`
- `e83bc6a5d feat(ui): the footprint panel says when this listing was read back`
- `1f2046cdf feat(ui): 再看一遍 says it is reading, and cannot be pressed twice`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
