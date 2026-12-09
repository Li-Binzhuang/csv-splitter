# csvx 夜间检查点（2026-12-09 16:00）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1730**：`区 NS` 混合编码提醒上线；并明确它**故意不覆盖**哪种乱码, fix, accepted
  - 证据：验收：前端 `npm test` → **935/935 passed**（`sourceencoding.test.mjs` 5 条）；真机（`walk_400.mjs`）
- **Round 1729**：`区 MY` 报表面板两条失败文案真机验过；顺带纠正「404」这个假设, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1728**：macOS 的红是**没装依赖**，不是测试坏；工作流补 Node + npm ci, fix, accepted
  - 证据：**恢复后** → **「4/4 notice checks passed」+「ui-e2e: ok」**；`sh -n scripts/check_ui_e2e.sh` 通过
  - 证据：`| ui-e2e: bundle is stale; building` / `| sh: tsc: command not found` / `== stage ui-e2e failed after 0.5s ==`——

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%
跳过（最近 2 天）：ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×8（最近 2026-12-09 15:18，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `7bb8e4a6 test(ui): both report failures walked, and the 404 assumption corrected`
- `2f944b17 docs: round 1728 — macOS had no frontend install, and the stage now says so`
- `4f660063 fix(ci): the macOS gate was failing on a missing install, not a broken test`
- `14431ea7 test(e2e): one menu opener, verified from both initial states`
- `2418a5c9 docs: round 1726 — the 'job panel' does not exist; retry belongs on the notice`
- `a5bcb50f docs: round 1725 — the guard is installed where it costs seconds, not a CI round trip`
- `75667c17 fix(docs): bind the baseline-update record to its script, and hook the guard locally`
- `64aae905 docs: round 1724 — sentinels we throw ourselves now reach the translator`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
