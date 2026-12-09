# csvx 夜间检查点（2026-12-09 10:40）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1682**：给「死菜单项」加静态守卫：菜单 id 必须有处理器, test, accepted
  - 证据：验收：前端 **915/915**（`menus.test.mjs` 9 passed，新增 `every menu command has somebody to handle it`）、`typecheck=ok`
  - 证据：验收：前端 **914/914**、`typecheck=ok`；真机（`walk_295*.mjs`）
  - 证据：验收：前端 **914/914**（`menus.test.mjs` 8 passed，新增 `no dialog title is just its menu label rearranged`）、`typecheck=ok`；真机（`walk_294.mjs`）
- **Round 1681**：插入 → 备注… 点是没反应的死菜单项；注释标题还是英文, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1680**：「同一组字换个顺序」也是两个名字：格式转换 vs 转换格式，并加静态守卫, fix, accepted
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

- `fb119acf fix(ui): 插入 → 备注… stops being a dead menu item`
- `e4b0b3be fix(ui): 格式转换 keeps its word order, and an anagram title is now a test failure`
- `5c827620 fix(menus): one dialog, one menu name — 分组汇总 becomes a search keyword`
- `dedaa1a8 fix(ui): 数据校验 keeps its menu name, and reports in Chinese`
- `6d64801b feat(e2e): the stack prints the export-cap env combo, and only when the big sheet is there`
- `5ee3a21b test(e2e): the exportcap second pass opens the menu instead of guessing it is closed`
- `0b275d0e fix(cellrules): a malformed stored rule is skipped instead of breaking the notice`
- `7348f334 test(ui): snapshot compare walked to a verdict in four clicks`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
