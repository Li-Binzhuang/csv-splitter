# csvx 夜间检查点（2026-12-09 18:52）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1755**：`区 O2` 关闭：并发写入**不会静默覆盖**，但拒绝语是英文——已修, fix, accepted
  - 证据：验收：前端 `npm test` → **955/955 passed**（`errors.test.mjs` 14 条，新增「a stale write is described, not quoted」）；
  - 证据：真机（`/tmp/o2*.mjs`）：页面打开 `s.csv`（显示 `amount=10`）→ 另一端 `POST /edit` 改成 555（journal 变 2 条）→ 在页面改成 444 →
  - 证据：验收：前端 `npm test` → **954/954 passed**（`exportlimit.test.mjs`、`filteredexport.test.mjs` 的断言同步到新措辞）、`typecheck=ok`、构建通过
- **Round 1754**：`区 O5` 关闭：三处「最多 10 万行」改成「单个文件/每卷」，不再读成总量上限, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1753**：`区 NV` 关闭：筛选结果**本来就能全量导出**，只是打包不行；把拒绝语改成指路, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×16（最近 2026-12-09 18:43，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O6 后端英文错误句的**系统性**中文化
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `760db010 fix(export): the cap is per file, and three sentences now say so`
- `7f43c455 fix(export): a filtered pack refusal says how to get all the rows`
- `3d6d188d fix(ui): the tools drawer and the helpers behind it speak Chinese`
- `e3d42e67 chore(hooks): run clippy -D warnings on Rust changes, because a note did not stop me`
- `9637f826 fix(report): my furniture() split cmd_report's doc comment in half`
- `babe7420 fix(ui): the table tools toolbar speaks Chinese, and its counters explain themselves`
- `ceb42aee style(report): cargo fmt after the lang change`
- `f4c0a587 fix(ui): a notice belongs to the sheet that was written, not to the window`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
