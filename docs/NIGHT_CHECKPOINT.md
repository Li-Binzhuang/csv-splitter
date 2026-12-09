# csvx 夜间检查点（2026-12-09 19:21）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1765**：`区 O17` 关闭：错误提示旁给「这是什么意思」，一键把该句带进帮助, fix, accepted
  - 证据：验收：前端 `npm test` → **966/966 passed**（`errors.test.mjs` 19 条，新增「only a failure offers the help lookup」：5 条失败句为真、3 条成功句为假）；
  - 证据：验收：前端 `npm test` → **965/965 passed**（`errors.test.mjs` 18 条，新增「the help list is built from the rules, not written twice」
  - 证据：验收：前端 `npm test` → **964/964 passed**（`refusals.test.mjs` 4 条，新增「rule ids are semantic, not positional」）；
- **Round 1764**：`区 O15` 关闭：帮助面板里的「出错时这些话是什么意思」，直接由翻译表生成, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1763**：`区 O14` 关闭：规则 id 由位置编号改成语义名，插入新规则不再牵连全表, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 60%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×19（最近 2026-12-09 19:14，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O16 帮助面板其余两节
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `d5cb23c3 feat(help): the help panel explains the refusals, generated from the translator itself`
- `f588c3e7 refactor(errors): rule ids are names now, so inserting a rule cannot shift the inventory`
- `48f5a70d refactor(errors): mapped refusals name the rule that handles them`
- `8e2d6f09 test(ui): the refusal inventory covers core too — 45 to 79 sentences — and the guard had a bug`
- `67163c15 feat(gate): the refusal inventory is checked against the source it describes`
- `c5092184 test(ui): every mapped refusal is fed through the translator, not just spotted in the source`
- `85f8e99d refactor(errors): catch-all rules live in their own list, consulted last`
- `c2e4d61e fix(ui): three refusals I had filed as unreachable are reachable — mapped, and the rest now say why`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
