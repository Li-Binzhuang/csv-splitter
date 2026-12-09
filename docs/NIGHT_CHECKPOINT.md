# csvx 夜间检查点（2026-12-09 19:14）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1761**：`区 O12` 关闭：core 的英文报错也进清单——45 → 79 条；期间抓出守卫自身的一个 bug, fix, accepted
  - 证据：验收：`python3 scripts/check_refusals_sync.py` → **`refusals_sync=ok total=79`**（mapped **34** / raw **45**）；
  - 证据：`bash scripts/dev.sh gate` → **`== gate passed ==`**（32 段）；前端 `npm test` → **963/963 passed**
  - 证据：三、**抓出守卫自己的 bug**：`refusals.test.mjs` 先把词拼成 `[\s\S]*?` 通配再转义，**通配被转义成字面量**，导致「词不相邻」的句子被误判未映射（`Unknown archive format` 就是这样红出来的）
- **Round 1760**：`区 O8` 关闭：清单与源码的同步进了 gate，加一句英文拒绝就会红, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1759**：`区 O10` 关闭：把清单里每条 mapped 句子**当样例喂进翻译器**，覆盖从「文件里有没有」变成「运行时认不认」, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 60%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×19（最近 2026-12-09 19:14，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O13 `errors.ts` 的表与清单**互相引用**
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `67163c15 feat(gate): the refusal inventory is checked against the source it describes`
- `c5092184 test(ui): every mapped refusal is fed through the translator, not just spotted in the source`
- `85f8e99d refactor(errors): catch-all rules live in their own list, consulted last`
- `c2e4d61e fix(ui): three refusals I had filed as unreachable are reachable — mapped, and the rest now say why`
- `16875ea5 test(ui): every backend refusal is either translated or explained, and the list is generated`
- `29cacdb9 fix(ui): a stale write is explained in Chinese, and the reload path actually runs`
- `760db010 fix(export): the cap is per file, and three sentences now say so`
- `7f43c455 fix(export): a filtered pack refusal says how to get all the rows`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
