# csvx 夜间检查点（2026-12-18 06:29）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1951**：**#23 收口：查明行索引本来就是自动建立，删除多余的界面触发器；用测试固定事实**, test, accepted
  - 证据：三、`autoindex-e2e 5/5`：20k 行夹具，跳 100 行与跳 15,000 行**都不发 `/index` 请求**，首次读取已建索引；
  - 证据：完整 gate passed（autoindex 5/5、exportverify 6/6、splitblocks 14/14）
  - 证据：README、UI_REACH 与全部新 e2e）：columns 6/6、splitblocks 14/14、exportverify 6/6、message_rules/doc_counts 均绿
- **Round 1950**：**夜间收尾：最宽改动面 gate 复跑 + 交接定稿 + UI_REACH 进度行**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1949**：**甲堆 #6：导出可选的「导出后校验」勾选，真跑拆→合→cmp，两行结果**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 20%
跳过（最近 2 天）：ui-visual ×37（最近 2026-12-18 06:29，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `a1d29a62e test(index): #23 needed proof, not a button — the sparse index is already built on first page read`
- `7279e6a93 docs(progress): close the night with one progress line and a handover that says where to start`
- `33bfefe1d feat(export): an opt-in 「导出后校验」 that runs the real split→merge→byte compare`
- `15719c128 test(ui-e2e): prove the archive merge round-trips, and close #12/#13 in the reach table`
- `6249c7046 docs(progress): Round 1851 — #12 closed with size split, measured numbers for all four steps`
- `dc787f1cb feat(split): 「按大小」 joins 「按块数」 on the page, so a size budget is reachable`
- `bae7565af feat(split): `/split` takes a byte budget, so 「每卷不超过 X MB」 has a route`
- `886890c8b docs(progress): Round 1851 records the three landed steps and the size-split remainder`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
