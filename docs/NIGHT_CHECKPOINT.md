# csvx 夜间检查点（2026-12-09 13:45）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1708**：`区 MH` 体积/耗时基线进 gate：`volume-baseline` 阶段, test, accepted
  - 证据：验收：新脚本 `scripts/check_volume_baseline.py` —— `--self-test` → **`volume_baseline_self_test=ok`**（三条判据：带内通过 / 体积越界报错 / 成员数不符报错）；
  - 证据：随后不带参数跑 → **`volume_baseline bytes=35128494 seconds=5.268 members=10 fixture_ms=1248`**，exit 0；
  - 证据：`bash scripts/dev.sh gate` → **`== volume-baseline ok (7.1s) ==`**，整轮 **`== gate passed ==`**；基线从 27 → **28 段**
- **Round 1707**：`区 MA` 高并发实测：8 → 128 并发全成功，墙钟近似线性, test, accepted
  - 证据：验收（工具新增 `scripts/check_concurrency.py`，`--self-test` 通过；活服实测 `--levels 8,16,32` → `concurrency=ok`，每次产物同为 `3,536,635` B）：500,000 行夹具，每卷 100,000 行 × 5 卷；每个并发数跑两轮
  - 证据（待核）：验收（本机、500,000 行夹具 15 MB，每卷 100,000 行 × 5 卷 = 3,536,635 B/次；每个并发数跑两轮）
  - 证据（待核）：| 8 | 0.67–0.69s | 8/8 · 0 | 0.65–0.68s | 0.67–0.68s |
- **Round 1706**：`区 MD` 跳过记录的生命周期：按天开窗，并在文案里写明窗口, fix, accepted
  - 证据：验收：`python3 scripts/lib/gate_skips.py --self-test` → **`gate_skips_self_test_failures=0`**（4 条仍全过）；

证据计数：可核查 5 条 / 待核 2 条
证据趋势：当前 29%，上次 29% →，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×5（最近 2026-12-09 13:44，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**21**
- 工作区：有未提交改动

## 最近提交

- `dab60fc7 test(perf): concurrent packing is linear to 128 requests, with identical bytes`
- `f2841b05 docs: round 1706 — skip records are windowed, and the line says which window`
- `d38537e7 fix(gate): the skip summary says which window it counted`
- `88ecfac5 docs: round 1705 — gate green, and both red stages were noise or wording`
- `76c57d03 docs: round 1704 — the pack refusal path joins the shared parser`
- `16c47878 refactor(pack): the last hand-rolled refusal path uses the shared parser too`
- `23578140 docs: round 1703 — one refusal parser replaces three partial ones`
- `42e6aa44 refactor(errors): one parser for refusal bodies, because three copies each lost a piece`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
