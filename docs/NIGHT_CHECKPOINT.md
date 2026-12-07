# csvx 夜间检查点（2026-12-07 20:56）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1637**：区间填写的边界：分号值会拆成两次写入——已拦下, fix, accepted
  - 证据：验收：`frontend/tests/ranges.test.mjs` **5 passed**（新增 `a value the grammar cannot carry is refused, not spliced in`）、前端全套 **888/888**、`typecheck=ok`；
  - 证据：验收：真浏览器（`walk_247.mjs` / `walk_247c.mjs`，4 行 × 4 列夹具），Shift 选 2 行 × 2 列
  - 证据：验收：前端 **887/887**、`typecheck=ok`；真浏览器完整往返（`walk_246b.mjs` / `walk_246c.mjs`，4 行夹具）
- **Round 1636**：多格区间的预览数字与写入一致, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1635**：「预览填充」按钮点了没反应：守卫还要求 focus, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 NO 单格编辑的分号守卫
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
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
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `e76d503a docs(progress): a 2x2 range fill writes exactly what the preview promised`
- `7f62f045 fix(ui): 预览填充 works for a single selected cell`
- `8e12cebd fix(api): two identical row windows in flight are one request`
- `3d5d424c revert(web): drop the tail prefetch — three A/B runs found no benefit`
- `e6cf2cd8 docs(progress): a second compressed sheet shows no prefetch benefit`
- `0a37c1ce fix(web): prefetch only when the scroll is compressed, not above a guessed row count`
- `083a09a8 feat(web): prefetch the tail block so the drag to the end needs no network`
- `87a680f1 fix(perf): the benchmark was timing row numbers, not data`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
