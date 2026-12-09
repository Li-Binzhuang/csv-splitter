# csvx 夜间检查点（2026-12-09 11:12）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1690**：`区 MN` 卷数一致性守卫：前端 partCount 与后端 /export parts 对齐, test, accepted
  - 证据：接进 `scripts/check_ui_e2e.sh`（`e2e_stack up` 之后）→ 实跑输出 **`params=ok (41 个调用点)` / `parts_parity=ok rows=3 limit=2 needed=2` / `4/4 notice checks passed`**
  - 证据：验收：`python3 scripts/write_night_checkpoint.py` 连跑两次 → `docs/NIGHT_EVIDENCE.json` **行数稳定 30**、末行 `{"round": 1688, "named": 3, "pending": 0, "share": 0.0}` 不变
  - 证据：验收：同一台机器、无并发时 `cargo test -p csvx-core --features sql --quiet` → **`real 7.56s`**（966 passed + 4 + 3），基线记的是 **7.37s**——
- **Round 1689**：`区 MJ` 前提不成立：证据历史一直在写，30 行是设计上限, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1688**：批注列表走到底：2 步、搜索可用；顺带确认「表头批注不显示」是既有行为, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过：ui-visual ×1（最近 2026-12-09 11:05，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 NC：分卷对话框两卷时直接给「下载第 1 卷 / 第 2 卷」两个按钮，不再让用户改 URL。
- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 NC 报表超时的真实长耗时
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MO 大卷的实测证据
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**3**
- 工作区：有未提交改动

## 最近提交

- `6474fbfa docs: 区 MJ was already done — 30 rows is the cap, not a stopped writer`
- `f2eb7b1f test(ui): the comments list walked, and header-row notes are invisible`
- `b07e7443 docs: the tests-sql slowdown was contention, and the baseline stays clean`
- `62c00599 chore: make the full gate pass again after today's edits`
- `52a231db test(e2e): compare what api.ts sends with what /spec accepts`
- `29d3f53f fix(api): no hand-built query strings, and the export preview speaks Chinese`
- `c90f0af3 fix(api): a stray '?' made 单元格详情 unusable`
- `2077df12 test(menus): a menu command without a handler is now a test failure`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
