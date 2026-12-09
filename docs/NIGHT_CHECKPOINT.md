# csvx 夜间检查点（2026-12-09 16:24）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1735**：`区 NV` 的一手事实：**单卷导出本来就支持筛选**，只有 ZIP 打包不支持, test, accepted
  - 证据：一条短证据：`scripts/check_filtered_parts.sh` → `filtered_parts=ok`，两段断言都过（筛选分卷 50,001 行 / 打包 400）
  - 证据（待核）：验收（活服务实测，300,000 行夹具 / 其中 paris 100,000 行）
  - 证据（待核）：`GET /export?path=f.csv&format=csv&where=city%3Dparis&limit=50000&start=0` → **200，445,012 B，50,001 行**（含表头，首行 `paris,0`）；
- **Round 1734**：`区 NA` 关闭：200k 夹具下**真浏览器**跑通 27/27, test, accepted
  - 证据：一条短证据：`check_exportcap_e2e.mjs` → 27/27 passed
  - 证据（待核）：**`27/27 checks passed`**；其中关键三条实测：**「打包只支持整表的全部列…」（部分选列时禁用打包并给出一键恢复）**
  - 证据（待核）：二、**为什么之前炸在对话框**：4 行的 `t.csv` 上「分卷导出」这一屏根本不会出现，7 条断言因此**在错误的表上静默跑过**——直到某条等不到对话框才暴露
- **Round 1733**：`区 MF` 关闭：两步在 ubuntu CI 上真的绿了；macOS 的 ui-e2e 也通过了，下一处是 bash 3.2, fix, accepted
  - 证据：「Evidence trend replays」→ **`evidence_replay=ok`**（`rounds=30 window=5`）；「Volume baseline still holds」→ **`volume_baseline bytes=35,128,494 seconds=6.974 members=10`**
  - 证据：macOS run `48254985766`：**`== ui-e2e ok (33.2s) ==`**（上一轮还是 `sh: tsc: command not found`）——**补 Node+npm ci 直接把它修好了**；
  - 证据：下一处失败：`== stage ui-visual failed after 74.6s ==`，日志 **`check_visual_gate.sh: line 106: extra[@]: unbound variable`**

证据计数：可核查 5 条 / 待核 4 条
证据趋势：当前 44%，上次 33% ↑，近 30 次最高 67%
跳过（最近 2 天）：ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×8（最近 2026-12-09 15:18，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `c52857ce test(export): a script that asks the filtered-parts question out loud`
- `6daff95f docs: per-volume export already honours a filter; only the ZIP pack refuses one`
- `a7657798 docs: round 1734 keeps a short named sentence beside the long one`
- `20e6a38f test(e2e): the export-cap flow runs green on a generated 200k fixture`
- `f2ce6e42 docs: round 1733 — both CI steps green on ubuntu; macOS moved from install to bash 3.2`
- `ce16da4a fix(gate): an empty array under set -u breaks macOS, not Linux`
- `f1e123a2 docs: round 1732 — the two new gate stages now run on ubuntu CI as well`
- `e69fa983 ci: run the trend replay and the volume baseline on ubuntu too`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
