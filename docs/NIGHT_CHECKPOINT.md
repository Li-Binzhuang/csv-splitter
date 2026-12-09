# csvx 夜间检查点（2026-12-09 14:50）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1715**：CI 三平台现状更新：ubuntu 绿、Windows 绿、macOS 红在 `tests` 且看不到是哪条, fix, accepted
  - 证据：macOS 日志里现在**能读到阶段名**（`== stage tests failed after 372.1s ==`），但**读不到是哪条测试**——修了 `gate.sh` 的输出顺序
  - 证据：一、**根因**：`gate.sh` 失败时 grep `^error`，而 CLI 自己的测试把 `error: --by-column …` 当**预期 stderr** 打出来，20 行预算被噪音吃光
  - 证据：二、**改法**：先打 `---- <name> stdout ----` 与 `test <name> ... FAILED`（最多 6 行），再打噪音；用合成日志验过模式匹配
- **Round 1714**：打印预览与分页预览走通：两个对话框都 2 步、都在动手前说清范围, test, accepted
  - 证据：验收（补记测试数字）：前端 `npm test` → **931/931 passed**（打印/分页两个对话框的开关与估算行数由 `PrintDialog`/`PageSetup` 相关单测覆盖，真机走查见上面的 `walk_331*.mjs`）
  - 证据（待核）：**视图 → 打印预览…** → 「p.csv · 当前窗口 2 行」、页眉/页脚可填、纸张 A4/Letter、方向横/纵、每页行数，并自述 **「预计 1 页（每页 40 行估算）」**
  - 证据（待核）：**视图 → 分页预览…** → 「共 2 行 × 2 列 · 当前 1 页」，每页行数（5–200）/列数（1–40）可调，**「共 1 页 · 第 1 页 · 每页 40 行 × 8 列」**，含「在表格里显示分页虚线」开通与「应用并显示分页线 / 完成」
- **Round 1713**：docs 守卫第 5 次抓到我：把「规矩」写进文件开头, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` → **25 passed**；CI 上一笔（`d25f675d`）的 CI run **success（5m30s）**，确认前两次的修法有效
  - 证据：一、**第 5 次同类**：Round 1712 里写「判据里保留了自测（`evidence.py <选项>`）」，**同一行没有 `scripts/` 路径** → 被当成 CLI 承诺的选项

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 50% ↓，近 29 次最高 50%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-09 14:21，baseline is from another renderer）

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
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `9c137fa5 fix(docs): round 1714 names the test that covers it, so the checkpoint is current`
- `93c4a30a docs: round 1715 — macOS fails in tests, and gate.sh now says which test`
- `bd3fd315 fix(gate): say which test failed, before the expected 'error:' noise`
- `acaa54ef test(ui): the print and page-setup dialogs walked`
- `1dc40491 docs: round 1713 — the flag rule now lives at the top of progress.md`
- `90c9eaf8 docs: write the flag convention where it will be read, and fix round 1712`
- `040d4576 test(gate): replay the evidence trend over the real history`
- `c161236d docs: round 1711 — the convert dialog joins the shared refusal parser`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
