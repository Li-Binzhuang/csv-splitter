# csvx 夜间检查点（2026-12-03 13:15）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1570**：区 KW 抽检唤醒的测试：5 个都在测活代码，另外揪出 2 个"只为测试活着"的模块, refactor, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **11/11**、前端全套 **816/816**（上轮 817，删掉 2 个死测试）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 197.2s，`ui-visual ok 1.4s`）
  - 证据：处理：两个模块与它们的测试一起删除，并从 `npm test` 里摘掉（**817 → 815**）
- **Round 1569**：区 KV 21 个休眠测试：全部唤醒，其中 1 个早已坏掉, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **10/10**、前端全套 **817/817**（上一轮 795）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 197.9s，`ui-visual ok 1.4s`）
  - 证据：做法：把白名单里 21 个文件逐个 `node --test` 跑一遍——**20 个直接通过**，`filterop.test.mjs` 报
- **Round 1568**：区 KU 全界面路径检查 —— 干净，但查出我自己的两轮说谎, fix, accepted
  - 证据：验收：`frontend/tests/ui-paths.test.mjs` **3/3**、`guards.test.mjs` **10/10**、前端全套 **795/795**（上一轮报的是 782）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **196.6s**，`ui-visual ok 1.6s`）
  - 证据：二、**真正的问题在这里**：给这条规则写守护测试时发现，`tests/reportkinds.test.mjs`（R1566）与 `tests/reportpaths.test.mjs`（R1567）

证据计数：可核查 9 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KX 列宽与冻结的持久化
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `28637fc5 refactor: drop two modules that only their own tests still called`
- `884e5b51 docs(aoci): index the wake-up of the dormant tests`
- `ab104f23 docs: record the dormant-test round`
- `a990385e test: wire the 21 dormant test files and fix the one that had rotted`
- `2a6a100c docs(aoci): index the test wiring rule`
- `a0eb3456 docs: KU gate numbers`
- `747b371e test: a new test file must be wired into a script, and the UI must not print absolute paths`
- `5c1e0b2c docs(aoci): index the report path cleanup`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
