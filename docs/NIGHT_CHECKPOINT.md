# csvx 夜间检查点（2026-12-09 10:30）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1677**：校验规则走到底；顺手修掉「坏规则把提示条打成 TypeError」, fix, accepted
  - 证据：验收：前端 **908/908**（`cellrules.test.mjs` 3 passed，新增「malformed stored rule is skipped」）、`typecheck=ok`；真机（`walk_290*` / `walk_291b.mjs`）
  - 证据：验收：真机（`walk_289*.mjs`，2 行夹具）——**数据 → 快照对比… → 保存当前结果（A）→ 保存当前结果（B）** = **4 次点击**
  - 证据：验收：真机（`walk_288*.mjs`，3 列夹具）——**数据 → 列分组… → 填组名「金额组」+ 选 `amount` → 创建分组 → 折叠** = **4 次点击 + 输入**
- **Round 1676**：快照对比走到底：4 步出结论, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1675**：列分组走到底：折叠后表头真的少一列, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%

## 未完成（结构不同的多项）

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

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `7348f334 test(ui): snapshot compare walked to a verdict in four clicks`
- `a6489d03 test(ui): a column group walked to a narrower grid`
- `24b83ced test(ui): adding a worksheet walked to a second tab in three clicks`
- `f67ecf67 test(ui): conditional formatting walked to coloured cells, and its placeholders speak Chinese`
- `38620e3e test(ui): the report panel walked to a rendered report in three clicks`
- `32b88282 test(ui): the import dialog walked to a three-row sheet in three clicks`
- `72b328d3 fix(ui): the replace notice promised one undo and now has the button`
- `fa4105d9 test(ui): the chart board walked to a rendered card in three clicks`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
