# csvx 夜间检查点（2026-12-16 14:02）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1866**：**两个「未测」都变成带数字的结论：刷新 ∞ / 110 ms；CLI↔serve 58 ms 互相知情**, docs, accepted
  - 证据：三、新增 Rust 回归 `a_blind_write_reports_the_value_it_replaced`（三态：覆盖旧值 / 同值 null / 带 expect 409）；`serve` **229 passed**、clippy 干净、docs 守卫 25
  - 证据：二、新 lib `stalejournal.ts`（**4 条测试**）：句子拼装、未知时间说「时间未知」而不是印 1970、两个选择的说明；**时间带秒**——
  - 证据：三、面板文案从「编辑会丢」改成「**转换会把编辑一起写进产物（原文件不动）**」——说的现在是事实，不是警告；`batchconvert` **13 passed**、前端 **1081**
- **Round 1865**：**盲写点名覆盖值 + 撞端口说人话（只出声、不改语义）**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1864**：**「两个人同时改同一张表」实测：不同格子都在，覆盖只发生在不带 expect 的请求**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 17%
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

- `a281bfcaf docs(progress): close the day that asked what happens after a user makes a mistake`
- `75a6957f7 feat(serve): a blind write names the value it replaced, and a busy port says so in words`
- `71da10883 docs(concurrency): two tabs editing one sheet, measured, including who overwrites whom`
- `e43fe3cc4 feat(serve): the stale-journal notice now shows the evidence it is built on`
- `eac99265d feat(serve): a journal older than its base says so, and can be discarded on purpose`
- `f38f108c0 docs(queue): both ways to bind edits to the file, priced, including what a failed migration costs`
- `bee07b436 docs(loss): renaming a sheet drops its edits, and a stray journal can edit the wrong table`
- `b4fc5325b docs(queue): the conversion decision names the three options, and why the safe-looking one was rejected`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
