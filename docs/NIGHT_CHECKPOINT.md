# csvx 夜间检查点（2026-12-09 13:35）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1707**：`区 MA` 高并发实测：8 → 128 并发全成功，墙钟近似线性, test, accepted
  - 证据（待核）：验收（本机、500,000 行夹具 15 MB，每卷 100,000 行 × 5 卷 = 3,536,635 B/次；每个并发数跑两轮）
  - 证据（待核）：| 8 | 0.67–0.69s | 8/8 · 0 | 0.65–0.68s | 0.67–0.68s |
  - 证据（待核）：| 16 | 1.13–1.16s | 16/16 · 0 | 1.06–1.11s | 1.11–1.15s |
- **Round 1706**：`区 MD` 跳过记录的生命周期：按天开窗，并在文案里写明窗口, fix, accepted
  - 证据：验收：`python3 scripts/lib/gate_skips.py --self-test` → **`gate_skips_self_test_failures=0`**（4 条仍全过）；
- **Round 1705**：全量 gate 通过；两处红都不是真回归, test, accepted
  - 证据：验收：`bash scripts/dev.sh gate` → **`== gate passed ==`**（27 段）；其中 `params=ok (41 个调用点)`、`parts_parity=ok rows=3 limit=2 needed=2`
  - 证据：一、**第一处红**：`every_documented_flag_exists` —— `progress.md` **开头第 26/27 行**（不是轮次记录里）写着 `npm --prefix frontend run …`
  - 证据：二、**第二处红**：`agent_api_honors_the_tool_allowlist` 报 `ConnectionReset`（os error 54）；**单独跑 1 passed** —— 是并发下的偶发

证据计数：可核查 4 条 / 待核 3 条
证据趋势：当前 43%，上次 0% ↑，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×4（最近 2026-12-09 13:32，baseline is from another renderer）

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
- [ ] 区 MH 体积预算回归
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**20**
- 工作区：有未提交改动

## 最近提交

- `f2841b05 docs: round 1706 — skip records are windowed, and the line says which window`
- `d38537e7 fix(gate): the skip summary says which window it counted`
- `88ecfac5 docs: round 1705 — gate green, and both red stages were noise or wording`
- `76c57d03 docs: round 1704 — the pack refusal path joins the shared parser`
- `16c47878 refactor(pack): the last hand-rolled refusal path uses the shared parser too`
- `23578140 docs: round 1703 — one refusal parser replaces three partial ones`
- `42e6aa44 refactor(errors): one parser for refusal bodies, because three copies each lost a piece`
- `8e9de21f docs: round 1702 — report failures parse their body instead of showing it`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
