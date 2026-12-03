# csvx 夜间检查点（2026-12-03 13:22）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1571**：区 KX 列宽持久化实测 + 给存储加上限, feat, accepted
  - 证据：验收：`frontend/tests/resize.test.mjs` **6/6**（新增 2 条）、前端全套 **818/818**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **198.0s**，`ui-visual ok 1.7s`）
  - 证据（待核）：浏览器实测：预置 35 个 sheet 后拖一次 → 存下来 **30 条**、`old0..old5` 被丢、`big.csv` 在末尾、值为 180
- **Round 1570**：区 KW 抽检唤醒的测试：5 个都在测活代码，另外揪出 2 个"只为测试活着"的模块, refactor, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **11/11**、前端全套 **816/816**（上轮 817，删掉 2 个死测试）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 197.2s，`ui-visual ok 1.4s`）
  - 证据：处理：两个模块与它们的测试一起删除，并从 `npm test` 里摘掉（**817 → 815**）
- **Round 1569**：区 KV 21 个休眠测试：全部唤醒，其中 1 个早已坏掉, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **10/10**、前端全套 **817/817**（上一轮 795）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 197.9s，`ui-visual ok 1.4s`）
  - 证据：做法：把白名单里 21 个文件逐个 `node --test` 跑一遍——**20 个直接通过**，`filterop.test.mjs` 报

证据计数：可核查 8 条 / 待核 1 条
证据趋势：当前 11%，上次 0% ↑，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KY 行高与冻结的持久化
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `40ae4283 feat(grid): cap the stored column widths at 30 sheets`
- `095d712d docs(aoci): index the live-code audit`
- `68e187d9 docs: record the live-code audit`
- `28637fc5 refactor: drop two modules that only their own tests still called`
- `884e5b51 docs(aoci): index the wake-up of the dormant tests`
- `ab104f23 docs: record the dormant-test round`
- `a990385e test: wire the 21 dormant test files and fix the one that had rotted`
- `2a6a100c docs(aoci): index the test wiring rule`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
