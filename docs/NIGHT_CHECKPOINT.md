# csvx 夜间检查点（2026-12-16 20:02）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1878**：**列宽的代价实测：常数级，不随行数涨（100k 18.4 ms/千行 → 1M 14.0 ms/千行）**, docs, accepted
  - 证据：`width_estimation_over_two_hundred_rows_is_microseconds`：**200 行估宽 = 756 µs**，断言 <2 ms
  - 证据：一、**全量 gate 绿**（`tests` 128.8 s、`ui-e2e` 69.4 s、`tests-sql` 16.6 s、`install-offline` 9.3 s），最后一笔改的是 `xlsx` 写入 → 已覆盖；
  - 证据：三、单测 `a_column_wider_than_sixty_gets_a_header_comment` 钉住；`core lib 941`、xlsx 相关 cli **64 passed**、clippy 干净
- **Round 1877**：**收工确认：gate 全绿（含 xlsx 写入的最后一笔），工作流计时已提交**, chore, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1876**：**超 60 的列有了出口：表头批注「双击列边可展开」（不改表头文字）**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×3（最近 2026-12-16 19:35，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `08ada76a0 chore(gate): close the day with the full gate green after the last write-path change`
- `69aac2bdd feat(xlsx): a capped column carries a header note explaining how to see the rest`
- `7790bef50 feat(xlsx): 列宽按前 200 行 p90 估算，中英文宽度分档`
- `4fdc19005 docs(progress): the handover now matches the day that actually happened`
- `cc0e5d0f3 fix(e2e): a waitFor timeout now says what it waited for and what was on screen`
- `f13bfd757 chore(gate): two failures were bookkeeping and a flake, not code`
- `51c104743 feat(ui): the read line says how long it has been sitting there`
- `1a81618d7 docs(xlsx): column widths by quantile rather than by guess, and the two rejected shapes`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
