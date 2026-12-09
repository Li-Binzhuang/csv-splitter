# csvx 夜间检查点（2026-12-09 18:10）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1744**：把「只改 hash 不重载」的教训变成机制：`openSheet()` 共享助手, fix, accepted
  - 证据：验收：前端 `npm test` → **943/943 passed**（新增 `opensheet.test.mjs` 3 条）；`bash scripts/check_scroll_bench.sh` → **`scroll_bench median=17.4ms`**、**`scroll_bench=ok`**（基准已改走该助手）
  - 证据：验收：前端 `npm test` → **940/940 passed**（`commandpalette.test.mjs` 13 条，新增「the palette can find a sheet by name」：3 个文件、60 个文件截断到 40、`open:` 前缀解析）；
  - 证据：验收：`gh run view 48272805285` → **`== gate passed ==`、`== gate exit=0 ==`，25m31s**（`ui-e2e ok 96.7s`、`volume-baseline` 跳过时间比较、`scroll-bench` 同机比较）；
- **Round 1743**：命令面板能按文件名打开表：40 个文件的目录不再只能滚动下拉, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1742**：**macOS gate 首次全绿**；`区 NL` 核对后决定不改）, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×12（最近 2026-12-09 17:37，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NX 工作流五步耗时进 gate
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `227e7bdf feat(palette): open a sheet by name from the command palette`
- `0633871e test(scroll): the benchmark quotes the page when it sees no rows; macOS gate is green`
- `6b289f78 test(scroll): one failure message instead of two; and 区 NB was already done in round 1042`
- `9ada10c1 feat(gate): a scroll benchmark that starts its own stack, and a lesson that came back`
- `b20bb362 fix(baseline): wall time is only compared on the machine that recorded it`
- `87d7824e docs(workflow): the in-app file list opens a sheet in 618ms, no system picker needed`
- `b406c458 fix(gate): my own bash 3.2 edit broke the visual stage by commenting inside a line continuation`
- `d4ff4803 fix(ui): a cell write says what changed and offers 撤销；plus the five-step workflow audit`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
