# csvx 夜间检查点（2026-12-03 19:34）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1599**：区 LY：文档里补一组「照着就能复跑」的实测数字, docs, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` **25/25**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **246.4s**，`ui-e2e ok 16.9s`、`ui-visual ok 12.4s`）
  - 证据（待核）：一、**先测再写**（3,000,000 行 × 4 列 `huge.csv`，30 卷，本机 loopback）
  - 证据（待核）：| 逐卷 30 次 `curl` | **27.2s** | **81 MB** | 30 |
- **Round 1598**：区 LX：把「分卷/整包」的契约写进 API 文档, docs, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` **25/25**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **218.8s**，`ui-e2e ok 16.6s`、`ui-visual ok 12.1s`）
  - 证据（待核）：25 项全绿
- **Round 1597**：区 LW：日期用本机的「今天」，不是 UTC 的, fix, accepted
  - 证据：验收：`cargo test -p csvx-core pack` **3 passed**（新增本地日测试）、`clippy -D warnings` / `fmt --check` 干净
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-e2e ok 16.8s`、`ui-visual ok 12.2s`）

证据计数：可核查 4 条 / 待核 3 条
证据趋势：当前 43%，上次 17% ↑，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LZ 打包的并发与内存
- [ ] 区 LK 视觉基线的 CI 可复现性
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `30947eab docs(aoci): index the documented archive contract`
- `704e0879 docs: the api-contract round`
- `7087e90a docs(api): write down the volume/archive contract, including the date rule`
- `34abb003 docs(aoci): index the local-day stamp`
- `9e279fac docs: the local-day round`
- `c547a5d6 fix(pack): the archive date is the user's date, not UTC's`
- `2b662612 docs(aoci): index the day-granularity archive stamp`
- `f586b5b4 docs: the archive-date round`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
