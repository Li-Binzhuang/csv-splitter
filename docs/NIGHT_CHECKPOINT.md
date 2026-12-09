# csvx 夜间检查点（2026-12-09 10:50）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1685**：新增「前端参数 vs 接口 /spec」对照检查，并接进 gate 的 e2e 阶段, test, accepted
  - 证据：验收：`node frontend/scripts/check_params.mjs http://127.0.0.1:8808` → **`params=ok (41 个调用点)`**；`bash scripts/check_ui_e2e.sh` → **params=ok + 4/4 notice checks passed**；
  - 证据：验收：前端 **917/917**（`apidedupe.test.mjs` 3 passed 新增「api.ts 不得手拼查询串」；`exportview.test.mjs` 3 passed 同步更新）、`typecheck=ok`；
  - 证据：真机（`walk_298*.mjs`）：导出预览请求是干净的 `/export?path=f.csv&format=json&limit=100`，摘要显示 **「预览 2 行 · 2 列 · 上限 100 行」**（改前 `2 row(s) previewed · 2 column(s) · limit 100`）
- **Round 1684**：把「手拼查询串」这条路封掉；导出预览摘要中文化, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1683**：`单元格详情` 整条功能是死的：多拼了一个 `?`；顺带中文化, fix, accepted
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

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `29d3f53f fix(api): no hand-built query strings, and the export preview speaks Chinese`
- `c90f0af3 fix(api): a stray '?' made 单元格详情 unusable`
- `2077df12 test(menus): a menu command without a handler is now a test failure`
- `fb119acf fix(ui): 插入 → 备注… stops being a dead menu item`
- `e4b0b3be fix(ui): 格式转换 keeps its word order, and an anagram title is now a test failure`
- `5c827620 fix(menus): one dialog, one menu name — 分组汇总 becomes a search keyword`
- `dedaa1a8 fix(ui): 数据校验 keeps its menu name, and reports in Chinese`
- `6d64801b feat(e2e): the stack prints the export-cap env combo, and only when the big sheet is there`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
