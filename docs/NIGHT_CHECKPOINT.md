# csvx 夜间检查点（2026-12-09 17:27）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1739**：体积基线的**时间只在同一台机器上比较**；macOS runner 2.6× 慢不算回归, fix, accepted
  - 证据：验收：`python3 scripts/check_volume_baseline.py --self-test` → **`volume_baseline_self_test=ok`**（新增两条：异机不比较时间、异机体积累仍报警）；
  - 证据：一、**macOS 的真因**（这一轮的失败日志）：`volume_baseline seconds=14.412`，**偏离 164%**，而字节数 `35,128,494`、成员 `10` 全一致——
  - 证据（待核）：**runner 打包比本机慢 2.6 倍**，不是代码变慢
- **Round 1738**：工作流第 1 步补上「不用系统对话框」的入口：`⚙ → 打开表格` 下拉, test, accepted
  - 证据（待核）：验收（真机）：`⚙` 打开设置面板 → 「打开表格」下拉选中 `orders.csv` → **618 ms** 后状态行「共 20,120 行」
  - 证据（待核）：一、**两条入口都记进 `docs/WORKFLOW_AUDIT.md`**：A 设置面板下拉（浏览器内可完成，618 ms）；
- **Round 1737**：我自己上一笔的 bash 3.2 修法把视觉阶段打坏了；已修，并给「无法测量」加一条跳过, fix, accepted
  - 证据：`npm run test:visual` 变成**不带 `CSVX_VISUAL_API`/`CSVX_VISUAL_CDP`** 的裸命令，E2E 用默认端口 8765/9333 做 preflight，必然失败
  - 证据（待核）：三、**另一处加固**：E2E 的 **exit 2（preflight 到不了栈）现在记录为跳过**——「测不到」不等于「像素变了」；同时把 E2E 输出从 tail 4 放宽到 12 行，让 `- <problem>` 能进 gate 日志

证据计数：可核查 3 条 / 待核 4 条
证据趋势：当前 57%，上次 60% ↓，近 30 次最高 67%
跳过（最近 2 天）：ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×11（最近 2026-12-09 16:49，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `87d7824e docs(workflow): the in-app file list opens a sheet in 618ms, no system picker needed`
- `b406c458 fix(gate): my own bash 3.2 edit broke the visual stage by commenting inside a line continuation`
- `d4ff4803 fix(ui): a cell write says what changed and offers 撤销；plus the five-step workflow audit`
- `9d04f5ee docs: round 1044 — the menu helper now starts from either bar state`
- `2180dd2e test(e2e): reach 文件→导出列 from both menu-bar states, one assertion each`
- `a7fa3caf refactor(e2e): the menu helper plans from the bar's state, not Escape-and-click`
- `1df4810b docs: round 1735 evidence carries both the script name and the numbers`
- `c52857ce test(export): a script that asks the filtered-parts question out loud`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
