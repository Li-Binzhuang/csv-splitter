# csvx 夜间检查点（2026-12-15 16:11）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1850**：**收尾确认：`check_deploy_doc.sh` 会不会在「文档改了脚本没改」时红——会了**, fix, accepted
  - 证据：验收：`scripts/check_relay_block.py` 现在同时查①标题在第 1 行 ②三行齐全 ③**块里出现今天的日期**（`2026-12-15` 或 `12-15`）；
  - 证据：一、**今天十笔第一次全量 gate**：`gate passed`（`tests` 135.6 s、`ui-e2e` 43.4 s；`relay-block` 0.07 s）
  - 证据：三、单元侧：前端 **1062 passed**；`scripts/check_relay_block.py --self-test` 覆盖「换一天没更新必须红」
- **Round 1849**：**「照部署文档做一遍」变成脚本：`deploy_doc=ok` + 进 gate**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1848**：**接力块的「陈旧」也能被挡住了：日期锚点检查 + gate 全绿**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 78%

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

- `20764902d docs(progress): the relay's own commit counts, since the last one is this one`
- `c426cd37e docs(progress): hand over a day that ended with documentation checking itself`
- `b3005e956 ci(deploy): following the deploy page is now a script, and it caught its own first version`
- `584ef40f0 ci(relay): a stale three-line handover is now a failure, and the gate is green again`
- `50b3a28a6 docs(progress): the relay line now carries the gate numbers, so the next reader does not have to re-run them`
- `3086517bd fix(progress): the three lines were buried under an eight-hour-old block, and ten commits had never been gated`
- `8bfb97c23 docs(progress): yesterday's walk becomes tomorrow's check`
- `e3600a4d0 fix(release): a checksum file that works after the tarball is copied, and the measured path to a first row`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
