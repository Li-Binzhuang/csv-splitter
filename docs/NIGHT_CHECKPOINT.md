# csvx 夜间检查点（2026-12-11 16:34）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1829**：跨表引用：**「5 行没有匹配」有名有姓、并能点过去**——后端 summary 原来被丢掉, feat, accepted
  - 证据：`frontend/tests/lookupreport.test.mjs` **3 passed**；前端套件 **1018/1018**；`cargo test -p csvx-cli --test docs` **25 passed**
  - 证据（待核）：验收：真机（`orders.csv` 30 行 / 3 行错 id / 2 行空键 + `customers.csv` 20 行）5 步 / 4.2 s 生成 `orders-lookup.csv`；
  - 证据（待核）：对话框给出 **`已生成 orders-lookup.csv：25 / 30 行匹配上，5 行没有匹配（显示 #N/A）`** + 两个按钮；
- **Round 1828**：那 13 个动作**查过都不写盘**；但下载会被误会成写盘，回执要说清去哪了, fix, accepted
  - 证据：同时查服务目录 → **仍只有 `messy.csv`**（没有多出文件）；`health.test.mjs` **13 passed**（新增守卫：回执必须含「浏览器下载目录」「没有写进服务目录」
  - 证据（待核）：且面板里出现 `PATHS.report/xlsx/export/book/style` 任一路由就报红）；前端套件 **1014/1014**
  - 证据（待核）：一、**「有没有写盘」是查出来的，不是假设的**：13 个动作只有两种行为（写剪贴板 / 交 Blob 给浏览器），没有一处调写盘接口
- **Round 1827**：面板里 **13 处动作点了毫无回执**：复制 11 + 导出 1 + 体检 1，全部统一成有回执, fix, accepted
  - 证据：`导出概览 CSV → 已导出「messy-overview.csv」`）；`health.test.mjs` **12 passed**（守卫：`writeText` 全文件只许出现 1 处）；前端套件 **1013/1013**
  - 证据（待核）：验收：真机逐个点击 10 个按钮（含「导出概览 CSV」），回执逐个正确（例：`复制唯一率（5 列） → 已复制 5 个列的不同值个数与占比`
  - 证据（待核）：四、**测量方法本身踩过坑**：回执 4 秒后消失，第一版脚本等 4.3 秒再读 → 全部读到 `NONE`；改成「点完立即读、下次点击前等回执消失」

证据计数：可核查 3 条 / 待核 6 条
证据趋势：当前 67%，上次 62% ↑，近 30 次最高 78%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-11 10:23，baseline was measured on Chrome/158.0.8127.108, this machine runs Chrome/159.0.8154.59）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O41
- [ ] 区 O42
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `4f289302b feat(lookup): say how many rows found no partner, and offer the filter that shows them`
- `7392e6a3f docs(lookup): walk the vlookup flow with a fixture that has unmatched keys`
- `ddae2b195 fix(stats): the export says where the file goes, because it does not go where the others go`
- `0af910345 fix(stats): thirteen actions in this panel did something without saying so`
- `b6b8b40cd feat(stats): the health findings as a paragraph you can paste to a colleague`
- `5c9be4dd5 feat(stats): say what the health check does not check, on the panel itself`
- `bb46d30d6 feat(stats): numbers that are text, the dirty kind that silently breaks totals`
- `240bcda89 docs(audit): measure what the health check misses on realistic dirty data`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
