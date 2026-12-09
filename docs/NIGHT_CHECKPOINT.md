# csvx 夜间检查点（2026-12-09 18:50）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1754**：`区 O5` 关闭：三处「最多 10 万行」改成「单个文件/每卷」，不再读成总量上限, fix, accepted
  - 证据：验收：前端 `npm test` → **954/954 passed**（`exportlimit.test.mjs`、`filteredexport.test.mjs` 的断言同步到新措辞）、`typecheck=ok`、构建通过
  - 证据：验收：前端 `npm test` → **953/953 passed**（`exportparts.test.mjs` 24 条，新增一条断言拒绝语含「打包只能装未筛选的整表 / 每一卷都按当前筛选 / 逐卷下载」）；
  - 证据：验收：前端 `npm test` → **953/953 passed**（`sheetswitch.test.mjs` 4 条，新增「the drawer's helpers speak Chinese too」：frozen/protection/findall 三个 helper + 抽屉不得出现 `bars on/off`、`autofit on/off`、`row(s)`）；
- **Round 1753**：`区 NV` 关闭：筛选结果**本来就能全量导出**，只是打包不行；把拒绝语改成指路, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1752**：`区 O3` 关闭：抽屉与周边最后一层英文清掉，真机复验, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×16（最近 2026-12-09 18:43，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O2 两标签同时改**同一张表**的冲突提示
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `7f43c455 fix(export): a filtered pack refusal says how to get all the rows`
- `3d6d188d fix(ui): the tools drawer and the helpers behind it speak Chinese`
- `e3d42e67 chore(hooks): run clippy -D warnings on Rust changes, because a note did not stop me`
- `9637f826 fix(report): my furniture() split cmd_report's doc comment in half`
- `babe7420 fix(ui): the table tools toolbar speaks Chinese, and its counters explain themselves`
- `ceb42aee style(report): cargo fmt after the lang change`
- `f4c0a587 fix(ui): a notice belongs to the sheet that was written, not to the window`
- `4466e68c test(frontend): register menuitem in the npm test list`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
