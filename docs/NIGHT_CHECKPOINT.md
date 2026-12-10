# csvx 夜间检查点（2026-12-10 12:26）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1786**：夹具默认值统一：**「默认跑不起来」这一类的机制化收口**, test, accepted
  - 证据：验收：前端 `npm test` → **985/985 passed**（新增 `e2efixture.test.mjs` 2 条）；`bash scripts/check_ui_e2e.sh` → **exit=0 / `ui-e2e: ok`**（**8 段**）；
  - 证据：`e2e_wiring=ok scripts=26 wired=12 exempt=14`；**20 个脚本**的表名默认值现在都经 `fixtureSheet()`
  - 证据：验收：`bash scripts/check_ui_e2e.sh` → **exit=0 / `ui-e2e: ok`**，七段 **4/4 · 7/7 · 5/5 · 6/6 · 3/3 · 7/7 · 18/18**；
- **Round 1785**：`check_values_e2e` 修好并接线：根因是「脚本默认的夹具不存在」, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1784**：`check_range_e2e` 修好并接线：口径来自对话框，不再写死 1000/5000, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O38
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `3f946118 docs: note that the values fix is committed locally and waiting on the network`
- `174b4fa7 test(e2e): the values script defaulted to a fixture the gate does not have`
- `d7b056bf fix(e2e): the range script reads its bounds from the dialog, not from constants`
- `7848f0e6 test(e2e): second audit batch — one wires in, two are measured failures`
- `1aa3bdde test(e2e): three exempt scripts were judgements, not facts — all three run green and are wired`
- `0eef384b test(e2e): the last two quiet failures are loud now`
- `c025d43f test(e2e): a failing browser check names the assertion that failed`
- `6b37f805 perf(gate): the whole gate has a wall-clock budget, and going over it names the stages`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
