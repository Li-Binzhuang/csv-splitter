# csvx 夜间检查点（2026-12-03 20:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1601**：区 LK：把「哪个浏览器量的」变成基线的一部分, fix, accepted
  - 证据：验收：`frontend/tests/visualjudge.test.mjs` **11/11**、前端全套 **860/860**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **216.5s**，`ui-e2e ok 16.5s`、`ui-…
  - 证据（待核）：正常门禁 **2/2**
- **Round 1600**：区 LZ：8 个包同时打，内存只涨 60 MB, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` **25/25**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **222.4s**，`ui-e2e ok 16.8s`、`ui-visual ok 12.6s`）
  - 证据：二、**实测**（探针 `scripts/bench_pack.sh`（本轮新建，可复跑）：3,000,000 行 `huge.csv`，每包 30 卷，server 空闲 RSS **47.9 MB**）
  - 证据：没有改判据，而是把脚本**真写出来**：`scripts/bench_pack.sh` 一次量完「逐卷 vs 整包」与 1/3/8 并发和 RSS
- **Round 1599**：区 LY：文档里补一组「照着就能复跑」的实测数字, docs, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` **25/25**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **246.4s**，`ui-e2e ok 16.9s`、`ui-visual ok 12.4s`）
  - 证据：一、**先测再写**（探针 `scripts/bench_pack.sh`：3,000,000 行 × 4 列 `huge.csv`，30 卷，本机 loopback）
  - 证据（待核）：| 逐卷 30 次 `curl` | **27.2s** | **81 MB** | 30 |

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 25% →，近 30 次最高 44%
跳过：ui-visual ×1（最近 2026-12-03 20:31，baseline is from another renderer）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 MD 巨型文件的滚动条够不到表尾
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**4**
- 工作区：有未提交改动

## 最近提交

- `f66a9bd8 feat(ui): undo the condition from the empty state it emptied`
- `93752bea docs(progress): the skip-vs-pass round, and a one-click clear in the empty state next`
- `c9e86863 feat(gate): surface a skipped visual stage in the gate summary`
- `3593528c fix(visual): a stage that could not measure must not report as passed`
- `7213a356 docs(aoci): index the renderer fingerprint`
- `f508f656 docs: the renderer-fingerprint round`
- `59a24a60 test(visual): record the renderer flags, and refuse to compare across them`
- `74c9f37c docs(aoci): index the benchmark and the visual harness guards`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
