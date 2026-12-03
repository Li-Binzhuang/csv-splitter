# csvx 夜间检查点（2026-12-03 13:03）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1568**：区 KU 全界面路径检查 —— 干净，但查出我自己的两轮说谎, fix, accepted
  - 证据：验收：`frontend/tests/ui-paths.test.mjs` **3/3**、`guards.test.mjs` **10/10**、前端全套 **795/795**（上一轮报的是 782）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **196.6s**，`ui-visual ok 1.6s`）
  - 证据：二、**真正的问题在这里**：给这条规则写守护测试时发现，`tests/reportkinds.test.mjs`（R1566）与 `tests/reportpaths.test.mjs`（R1567）
- **Round 1567**：区 KT 报表里不再出现本机绝对路径, fix, accepted
  - 证据：验收：`frontend/tests/reportpaths.test.mjs` **5/5**、前端全套 **782/782**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **198.3s**，`ui-visual ok 1.6s`）
- **Round 1566**：区 KS 七块面板的首个焦点 + 报表面板不再要求写表达式, feat, accepted
  - 证据：验收：`frontend/tests/reportkinds.test.mjs` **4/4**、`tests/ui-language.test.mjs` **3/3**、前端全套 **782/782**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **195.7s**，`ui-visual ok 1.6s`）

证据计数：可核查 7 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KV 22 个历史遗留测试的去向
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `747b371e test: a new test file must be wired into a script, and the UI must not print absolute paths`
- `5c1e0b2c docs(aoci): index the report path cleanup`
- `52ab769a docs: KT gate numbers`
- `6323926b fix(report): the report shows the file name, not the machine's absolute path`
- `c719e363 docs(aoci): index the report buttons`
- `5288bef6 docs: KS gate numbers`
- `2831badd feat(report): the report panel offers buttons instead of a syntax to memorise`
- `60097bce docs(aoci): index the content-first focus rule`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
