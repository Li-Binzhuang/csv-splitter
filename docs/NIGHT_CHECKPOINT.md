# csvx 夜间检查点（2026-12-11 15:36）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1827**：面板里 **13 处动作点了毫无回执**：复制 11 + 导出 1 + 体检 1，全部统一成有回执, fix, accepted
  - 证据：`导出概览 CSV → 已导出「messy-overview.csv」`）；`health.test.mjs` **12 passed**（守卫：`writeText` 全文件只许出现 1 处）；前端套件 **1013/1013**
  - 证据（待核）：验收：真机逐个点击 10 个按钮（含「导出概览 CSV」），回执逐个正确（例：`复制唯一率（5 列） → 已复制 5 个列的不同值个数与占比`
  - 证据（待核）：四、**测量方法本身踩过坑**：回执 4 秒后消失，第一版脚本等 4.3 秒再读 → 全部读到 `NONE`；改成「点完立即读、下次点击前等回执消失」
- **Round 1826**：体检结论**一键复制成可粘贴的一段话**（含表名/行数/三条/未检查项）, feat, accepted
  - 证据：按钮旁出现 `已复制「messy.csv」的体检结论（3 处问题）`；`frontend/tests/healthreport.test.mjs` **3 passed**；前端套件 **1012/1012**
  - 证据（待核）：（`「messy.csv」30 行，体检发现 3 处问题：` + 三条编号 + `未检查：日期写法混杂…；前后空格与全角字符…`）；
- **Round 1825**：体检收尾：**「不查什么」写进界面**，不只写进文档, feat, accepted
  - 证据：点「像数字的文本」那句仍能定位（网格 **28 → 7 行**）；`health.test.mjs` **11 passed**（含「面板必须真的渲染 health-coverage」）；前端套件 **1009/1009**
  - 证据（待核）：验收：真机（脏表）点「体检」→ 三句之后直接跟着 **`体检不查：日期写法混杂（2026-01-01 与 2026/1/1 混在一列）；前后空格与全角字符（paris 与 ␠paris 分成两个值）`**；

证据计数：可核查 3 条 / 待核 4 条
证据趋势：当前 57%，上次 43% ↑，近 30 次最高 78%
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

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `b6b8b40cd feat(stats): the health findings as a paragraph you can paste to a colleague`
- `5c9be4dd5 feat(stats): say what the health check does not check, on the panel itself`
- `bb46d30d6 feat(stats): numbers that are text, the dirty kind that silently breaks totals`
- `240bcda89 docs(audit): measure what the health check misses on realistic dirty data`
- `690d559ea fix(palette): the button says 体检, so the palette has to find it by that word`
- `2fa133fef feat(stats): one click to the health summary, measured on a broken sheet`
- `87c3a2c61 feat(stats): clicking a finding narrows the grid, and the one that cannot says so`
- `331388ce5 fix(stats): the ragged line was missing, because analysis is not the sampled profile`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
