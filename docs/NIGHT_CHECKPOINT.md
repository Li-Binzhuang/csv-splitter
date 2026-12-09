# csvx 夜间检查点（2026-12-09 13:03）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1696**：枚举值不许直接渲染：加静态守卫，反向验证能抓住回归, test, accepted
  - 证据：验收：前端 **923/923**（`ui-language.test.mjs` 6 passed，新增 `aggregate enums are rendered through their labels, not raw`）
  - 证据：验收：前端 **922/922**、`typecheck=ok`；真机（`walk_308*.mjs`，`a.csv` 打开、`b.csv` / `c.csv` 可选）
  - 证据：验收：前端 **922/922**（`undoaction.test.mjs` 6 passed 新增「a column split offers one undo」）、`typecheck=ok`；真机（`walk_306*.mjs`）
- **Round 1695**：多表汇总走到底：3 步出结果；聚合下拉原来是英文, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1694**：`区 MU` 的一处：分列后现在能一键撤销, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过：ui-visual ×3（最近 2026-12-09 11:36，baseline is from another renderer）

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

- `0b14064e fix(ui): the multi-summary aggregate picker reads in Chinese, and the flow is walked`
- `7c51ed31 docs: round 1694 — split now offers 撤销分列, and the server's description is still English`
- `032670e2 fix(ui): a column split offers 撤销分列 instead of a sentence you cannot act on`
- `07b4d622 docs: record the CI triage — Windows fixed, macOS still red, logs now name the stage`
- `6cedb903 fix(gate): name the failed stage before the compiler noise`
- `691a97e7 test(frontend): the two volume buttons point at the per-volume URLs`
- `48702ba1 feat(frontend): two- and three-volume exports get their own download buttons`
- `df33a83f fix(core): process liveness compiles on Windows, where libc::kill does not exist`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
