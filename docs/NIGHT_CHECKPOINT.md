# csvx 夜间检查点（2026-12-09 14:58）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1717**：分卷打包失败也带「重试」，且重试是**续传**而不是重来, fix, accepted
  - 证据：验收：前端 `npm test` → **931/931 passed**、`typecheck=ok`；改动点：`deliverZip` 的 catch 分支改为 `setNotice(message, sticky, retry)`
- **Round 1716**：把「裸数字」问题前移到写作现场：生成器直接警告, fix, accepted
  - 证据：验收：`python3 scripts/write_night_checkpoint.py --self-test` → **`night_checkpoint_self_test_failures=0`**；
  - 证据（待核）：**反例验证**：临时追加一轮只写「**12.3s**」→ 生成器 stderr 出现
  - 证据（待核）：**「warning: round 9999（测试用的空轮次…）只有裸数字，没有点名测试——补一条「测试名 → N passed」」**；
- **Round 1715**：CI 三平台现状更新：ubuntu 绿、Windows 绿、macOS 红在 `tests` 且看不到是哪条, fix, accepted
  - 证据：macOS 日志里现在**能读到阶段名**（`== stage tests failed after 372.1s ==`），但**读不到是哪条测试**——修了 `gate.sh` 的输出顺序
  - 证据：一、**根因**：`gate.sh` 失败时 grep `^error`，而 CLI 自己的测试把 `error: --by-column …` 当**预期 stderr** 打出来，20 行预算被噪音吃光
  - 证据：二、**改法**：先打 `---- <name> stdout ----` 与 `test <name> ... FAILED`（最多 6 行），再打噪音；用合成日志验过模式匹配

证据计数：可核查 5 条 / 待核 2 条
证据趋势：当前 29%，上次 44% ↓，近 30 次最高 50%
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

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `87e78cad docs: round 1717 — the pack failure retries from where it stopped`
- `d3aa3de4 feat(ui): a refused pack offers 重试, and the retry resumes`
- `22989238 docs: round 1716 — the bare-number warning lands at write time`
- `4f121a95 feat(checkpoint): warn about a round whose numbers name no test, where it is written`
- `9c137fa5 fix(docs): round 1714 names the test that covers it, so the checkpoint is current`
- `93c4a30a docs: round 1715 — macOS fails in tests, and gate.sh now says which test`
- `bd3fd315 fix(gate): say which test failed, before the expected 'error:' noise`
- `acaa54ef test(ui): the print and page-setup dialogs walked`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
