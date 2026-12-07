# csvx 夜间检查点（2026-12-07 19:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1625**：报表渲染可以取消，也会超时, feat, accepted
  - 证据：验收：`frontend/tests/reportpaths.test.mjs` **7 passed**（新增 `a report that never arrives says so and says what to do`）、前端全套 **886/886**、`typecheck=ok`；
  - 证据：真机实测（`walk_236b.mjs`，用 `Network.emulateNetworkConditions` 把请求压到 10 秒）：点渲染后按钮变成 **「生成中…」+「取消」**，点取消后提示 **「已取消这次生成」**
  - 证据：验收：`frontend/tests/errors.test.mjs` **6 passed**（新增 `the browser's jargon is translated, not forwarded`）、前端全套 **885/885**、`typecheck=ok`
- **Round 1625**：ZIP 被拦下时给一键「改回全部列」, feat, accepted
  - 证据：验收：`frontend/tests/reportpaths.test.mjs` **7 passed**（新增 `a report that never arrives says so and says what to do`）、前端全套 **886/886**、`typecheck=ok`；
  - 证据：真机实测（`walk_236b.mjs`，用 `Network.emulateNetworkConditions` 把请求压到 10 秒）：点渲染后按钮变成 **「生成中…」+「取消」**，点取消后提示 **「已取消这次生成」**
  - 证据：验收：`frontend/tests/errors.test.mjs` **6 passed**（新增 `the browser's jargon is translated, not forwarded`）、前端全套 **885/885**、`typecheck=ok`
- **Round 1624**：浏览器自己的英文错误也翻成中文, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 6 条 / 待核 0 条
证据趋势：当前 0%，上次 44% ↓，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 NC 报表超时的真实长耗时
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MZ 浏览器真正收到的那份 ZIP
- [ ] 区 MN 前端卷数与后端卷数的一致性守卫
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MO 大卷的实测证据
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MV 区间写入的真机验证（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `1719a7ec fix(ui): the browser's own error words are translated too`
- `fb555d9c fix(ui): job notices say 列式缓存 · 进行中, not parquet · running`
- `e0464d2f fix(export): every file-writing job explains a failed write`
- `8a187eaa fix(export): copy and dedupe explain a failed write too`
- `d8844165 fix(export): a write failure says which file and what to change`
- `d3bc4b21 docs(progress): blocked request proves the report panel's failure message`
- `3c5409b4 docs(progress): the report panel's failure path needs a blocked request, not a dead backend`
- `1fb76443 test(e2e): the archive is opened and compared, not just announced`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
