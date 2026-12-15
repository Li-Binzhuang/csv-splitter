# csvx 夜间检查点（2026-12-15 17:04）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1852**：**代价表：删掉每一种产物会损失什么（逐条实测）**, docs, accepted
  - 证据：实测三处（`/tmp/jtest`）：**删 `x.csv.journal` 后同一格从 `999` 变回 `20`**（编辑的唯一存放处，不是"历史"）；
  - 证据：验收：`scripts/check_relay_block.py` 现在同时查①标题在第 1 行 ②三行齐全 ③**块里出现今天的日期**（`2026-12-15` 或 `12-15`）；
  - 证据：一、**今天十笔第一次全量 gate**：`gate passed`（`tests` 135.6 s、`ui-e2e` 43.4 s；`relay-block` 0.07 s）
- **Round 1851**：**「csvx 在我目录里留了什么」：只列清单、标可删、绝不删**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1850**：**收尾确认：`check_deploy_doc.sh` 会不会在「文档改了脚本没改」时红——会了**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 71%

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

- `a90073f97 docs(progress): the round's closing evidence, 1077 frontend tests green`
- `a602643e7 feat(csvx): csv names in the folder listing open that sheet`
- `795d9bbca feat(csvx): a big folder draws its first 200 rows and says how many are left`
- `0f32b8aeb feat(csvx): 'how much could I free' excludes edit history, and section rows look like headers`
- `5ef5360f9 feat(csvx): the folder listing groups its three kinds, and the todo list is rebuilt`
- `9436736b9 fix(csvx): the folder listing has one fixed order, not the disk's`
- `7be19bf76 fix(csvx): a failed folder listing no longer reads as an empty folder`
- `97a4f49c5 feat(csvx): a read-only 'what is in this directory' panel, and the route it needed`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
