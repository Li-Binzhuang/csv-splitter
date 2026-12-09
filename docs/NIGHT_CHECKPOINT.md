# csvx 夜间检查点（2026-12-09 10:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1678**：数据校验走到底；菜单名与对话框名不一致 + 结果是英文, fix, accepted
  - 证据：验收：前端 **912/912**（`checks.test.mjs` 3 passed 同步更新；顺带把漏挂的 `tests/stackenv.test.mjs` 接进 `npm test`）、`typecheck=ok`；
  - 证据：真机（`walk_292*.mjs`）：**数据 → 数据校验… → 选 `amount` / 「必须是数字」→ 添加规则 → 开始检查** = **4 次点击 + 选择**
  - 证据：三、**顺手修的守卫失败**：`guards.test.mjs` 报「新测试文件必须挂到某个 npm 脚本」——`tests/stackenv.test.mjs`（4 条测试，依赖 `scripts/lib/stackenv.mjs` 与 `sheetfixture.mjs`）在磁盘上但没接线
- **Round 1677**：校验规则走到底；顺手修掉「坏规则把提示条打成 TypeError」, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1676**：快照对比走到底：4 步出结论, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%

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
- [ ] 区 MN 前端卷数与后端卷数的一致性守卫
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MO 大卷的实测证据
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `6d64801b feat(e2e): the stack prints the export-cap env combo, and only when the big sheet is there`
- `5ee3a21b test(e2e): the exportcap second pass opens the menu instead of guessing it is closed`
- `0b275d0e fix(cellrules): a malformed stored rule is skipped instead of breaking the notice`
- `7348f334 test(ui): snapshot compare walked to a verdict in four clicks`
- `a6489d03 test(ui): a column group walked to a narrower grid`
- `24b83ced test(ui): adding a worksheet walked to a second tab in three clicks`
- `f67ecf67 test(ui): conditional formatting walked to coloured cells, and its placeholders speak Chinese`
- `38620e3e test(ui): the report panel walked to a rendered report in three clicks`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
