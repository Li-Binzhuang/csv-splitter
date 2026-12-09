# csvx 夜间检查点（2026-12-09 18:57）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1758**：`区 O9` 关闭：映射表按「先具体后通用」拆开；顺带修好非 HTTP 错误漏翻, fix, accepted
  - 证据：验收：前端 `npm test` → **961/961 passed**（`errors.test.mjs` 17 条：新增「narrow rules win over the catch-alls, wherever they sit」，并改写「a wrapped backend failure」）；
  - 证据：验收：前端 `npm test` → **960/960 passed**（`errors.test.mjs` 16 条，新增「refusals the interface can reach are in Chinese too」）；
  - 证据：验收：前端 `npm test` → **959/959 passed**（新增 `refusals.test.mjs` 3 条）；`python3 scripts/list_backend_refusals.py` → **`backend_refusals=45`**
- **Round 1757**：`区 O7` 关闭：抽检 raw 分类，3 条判断是错的——已提升并补理由, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1756**：`区 O6` 关闭：45 条后端拒绝句建立清单与守卫，不再「撞见一条补一条」, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 60%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×16（最近 2026-12-09 18:43，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O8 把「拒绝句清单」接进 gate
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `c2e4d61e fix(ui): three refusals I had filed as unreachable are reachable — mapped, and the rest now say why`
- `16875ea5 test(ui): every backend refusal is either translated or explained, and the list is generated`
- `29cacdb9 fix(ui): a stale write is explained in Chinese, and the reload path actually runs`
- `760db010 fix(export): the cap is per file, and three sentences now say so`
- `7f43c455 fix(export): a filtered pack refusal says how to get all the rows`
- `3d6d188d fix(ui): the tools drawer and the helpers behind it speak Chinese`
- `e3d42e67 chore(hooks): run clippy -D warnings on Rust changes, because a note did not stop me`
- `9637f826 fix(report): my furniture() split cmd_report's doc comment in half`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
