# csvx 夜间检查点（2026-12-09 19:17）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1763**：`区 O14` 关闭：规则 id 由位置编号改成语义名，插入新规则不再牵连全表, fix, accepted
  - 证据：验收：前端 `npm test` → **964/964 passed**（`refusals.test.mjs` 4 条，新增「rule ids are semantic, not positional」）；
  - 证据：`python3 scripts/check_refusals_sync.py` → **`refusals_sync=ok total=79`**；运行时重映射 **34/34 命中、unmatched 0、规则数 27**
  - 证据：验收：前端 `npm test` → **963/963 passed**；`python3 scripts/check_refusals_sync.py` → **`refusals_sync=ok total=79`**；
- **Round 1762**：`区 O13` 关闭：清单里的每条映射都指向**规则名**，悬空引用会红, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1761**：`区 O12` 关闭：core 的英文报错也进清单——45 → 79 条；期间抓出守卫自身的一个 bug, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 60%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×19（最近 2026-12-09 19:14，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O15 拒绝句清单进 `/spec` 的可发现性
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `48f5a70d refactor(errors): mapped refusals name the rule that handles them`
- `8e2d6f09 test(ui): the refusal inventory covers core too — 45 to 79 sentences — and the guard had a bug`
- `67163c15 feat(gate): the refusal inventory is checked against the source it describes`
- `c5092184 test(ui): every mapped refusal is fed through the translator, not just spotted in the source`
- `85f8e99d refactor(errors): catch-all rules live in their own list, consulted last`
- `c2e4d61e fix(ui): three refusals I had filed as unreachable are reachable — mapped, and the rest now say why`
- `16875ea5 test(ui): every backend refusal is either translated or explained, and the list is generated`
- `29cacdb9 fix(ui): a stale write is explained in Chinese, and the reload path actually runs`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
