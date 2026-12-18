# csvx 夜间检查点（2026-12-18 08:06）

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
跳过（最近 2 天）：ui-visual ×38（最近 2026-12-18 08:05，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `539f64266 docs(aoci): a refused proposal now carries the cost of refusing it`
- `2681c691b docs(ui-reach): the 17 / 0 / 8 total now sits directly under the title, and the handover points at f0c84b3aa`
- `f0c84b3aa docs(progress): the handover now says #23 was verified away, and the table top agrees with its rows`
- `a1d29a62e test(index): #23 needed proof, not a button — the sparse index is already built on first page read`
- `7279e6a93 docs(progress): close the night with one progress line and a handover that says where to start`
- `33bfefe1d feat(export): an opt-in 「导出后校验」 that runs the real split→merge→byte compare`
- `15719c128 test(ui-e2e): prove the archive merge round-trips, and close #12/#13 in the reach table`
- `6249c7046 docs(progress): Round 1851 — #12 closed with size split, measured numbers for all four steps`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
