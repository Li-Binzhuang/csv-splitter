# csvx 夜间检查点（2026-12-15 18:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1855**：**批量转换不再沉默：结果面板说「N 张有未落盘的编辑，转换只搬原文件」**, feat, accepted
  - 证据：一、`editedWarning(edited, total)` 三态（0 张不显示 / 部分 / 全部），`batchconvert.test.mjs` **13 passed**，且断言**不带 `**`**
  - 证据：实测（`/tmp/jtest`）：改成 `999` 后磁盘 `t.csv` 仍是 `20`；`/rows` 读到 `999` 是因为读取时叠加 journal；
  - 证据：实测三处（`/tmp/jtest`）：**删 `x.csv.journal` 后同一格从 `999` 变回 `20`**（编辑的唯一存放处，不是"历史"）；
- **Round 1854**：**把编辑过的表交出去：六种交法里两种静默丢编辑**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1853**：**把「journal 是编辑的唯一存放地」写进该被读到的地方**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%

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

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `ffcb844a9 fix(footprint): the section band uses a real theme variable instead of a guessed one`
- `c16432898 fix(handoff): export and copy carry the edits; copying a bare csv and batch conversion do not`
- `e95f9665b docs(loss): the journal is where an edit lives, not a log about it`
- `61a8826e8 docs(footprint): what deleting each kind of csvx file actually costs, measured one by one`
- `a90073f97 docs(progress): the round's closing evidence, 1077 frontend tests green`
- `a602643e7 feat(csvx): csv names in the folder listing open that sheet`
- `795d9bbca feat(csvx): a big folder draws its first 200 rows and says how many are left`
- `0f32b8aeb feat(csvx): 'how much could I free' excludes edit history, and section rows look like headers`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
