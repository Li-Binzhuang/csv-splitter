# csvx 夜间检查点（2026-12-09 16:11）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1731**：`区 MU` 收尾：粘贴对话框补「撤销粘贴」；顺带清掉其三句英文, fix, accepted
  - 证据：验收：前端 `npm test` → **935/935 passed**、`typecheck=ok`；真机（`walk_412.mjs`，完整流程）
  - 证据（待核）：对话框变为 **「从第 1 行「city」列开始粘贴 · 一段制表符分隔的行算一笔写入」**，预览 **「1 行 × 1 列 · 共 1 格」**
  - 证据（待核）：写入后提示 **「已把 1 个单元格作为一笔写入（1 步）」+「撤销粘贴」**（动作实测 `['撤销粘贴']`）
- **Round 1730**：`区 NS` 混合编码提醒上线；并明确它**故意不覆盖**哪种乱码, fix, accepted
  - 证据：验收：前端 `npm test` → **935/935 passed**（`sourceencoding.test.mjs` 5 条）；真机（`walk_400.mjs`）
- **Round 1729**：`区 MY` 报表面板两条失败文案真机验过；顺带纠正「404」这个假设, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 2 条 / 待核 2 条
证据趋势：当前 50%，上次 0% ↑，近 30 次最高 67%
跳过（最近 2 天）：ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×8（最近 2026-12-09 15:18，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `a2ac9a25 feat(ui): say when a header cannot be decoded, and be clear about what that misses`
- `7bb8e4a6 test(ui): both report failures walked, and the 404 assumption corrected`
- `2f944b17 docs: round 1728 — macOS had no frontend install, and the stage now says so`
- `4f660063 fix(ci): the macOS gate was failing on a missing install, not a broken test`
- `14431ea7 test(e2e): one menu opener, verified from both initial states`
- `2418a5c9 docs: round 1726 — the 'job panel' does not exist; retry belongs on the notice`
- `a5bcb50f docs: round 1725 — the guard is installed where it costs seconds, not a CI round trip`
- `75667c17 fix(docs): bind the baseline-update record to its script, and hook the guard locally`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
