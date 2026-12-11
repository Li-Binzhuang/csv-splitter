# csvx 夜间检查点（2026-12-11 14:27）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1824**：真实脏数据：**「像数字的文本」进体检**——1 次点击看清，且能点到那批行, feat, accepted
  - 证据：验收：真机（`frontend/tests/fixtures/dirty-realistic.csv`，30 行）点「体检」→ 三句，其中
  - 证据：`frontend/tests/numbertext.test.mjs` **3 passed**、`health.test.mjs` **10 passed**（含「没抽样就不许说」）；前端套件 **1008/1008**
  - 证据（待核）：**`「amount」有 15 格是「像数字的文本」（抽样 30 行）——合计会算不出来`**；点这句 → 网格 **28 → 7 行**；
- **Round 1823**：体检入口的**可发现性**：按钮叫「体检」，命令面板搜不到, fix, accepted
  - 证据：`frontend/tests/health.test.mjs` **8 passed**（新增守卫：搜 体检/健康/空值/重复 都必须找到 `panel:stats`）；前端套件 **1003/1003**
- **Round 1822**：体检端到端验收：**1 次点击**三句齐，第 2 次点击定位到问题行, feat, accepted
  - 证据（待核）：验收：headless 真机（`messy.csv`）——页面打开即见表（**0 次点击**）→ 点「**体检**」（**1 次**，8.1 s 内三句齐）→
  - 证据（待核）：点「city 有 20 个空值」（**2 次**）→ 网格视口 **28 → 22 行**；实测文本
  - 证据（待核）：`这张表有 3 处需要看一眼 / 4 行和表头的列数不一致（各列合计 4 处） / 「city」有 20 个空值（33.3%） / 「note」里「ok」出现 45 次（占 75.0%）`；

证据计数：可核查 3 条 / 待核 4 条
证据趋势：当前 57%，上次 71% ↓，近 30 次最高 78%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-11 10:23，baseline was measured on Chrome/158.0.8127.108, this machine runs Chrome/159.0.8154.59）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `240bcda89 docs(audit): measure what the health check misses on realistic dirty data`
- `690d559ea fix(palette): the button says 体检, so the palette has to find it by that word`
- `2fa133fef feat(stats): one click to the health summary, measured on a broken sheet`
- `87c3a2c61 feat(stats): clicking a finding narrows the grid, and the one that cannot says so`
- `331388ce5 fix(stats): the ragged line was missing, because analysis is not the sampled profile`
- `8c7d81628 fix(stats): a sampled view must say that ragged was not checked`
- `aab955a7f feat(stats): say what is wrong with the sheet, in three sentences`
- `f2638268e perf(e2e): tabs waits for the count it already checks`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
