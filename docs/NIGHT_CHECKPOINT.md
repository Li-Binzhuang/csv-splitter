# csvx 夜间检查点（2026-12-17 02:01）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1893**：**同名替换实测：编辑会落到错的表上；mtime 一旧连横幅都没有；对已消失的列写是「假成功」**, docs, accepted
  - 证据：二、新增 `crates/cli/tests/export_claims.rs`（**3 passed**）：①「首行固定不动」→ 60 行表断言 `state="frozen"`；
  - 证据：二、**机制（可挡住下一个实例）**：`frontend/tests/guards.test.mjs` 新增两条——①`onClick` 里出现 `refreshMeta` 就失败（只允许出错「重试」一处）；
  - 证据：三、**反向验证**：把年龄行按钮改回 `refreshMeta` 跑 `npm test` → **`发现 2 处 onClick 里直接调 refreshMeta`**；还原后 **1101 passed**
- **Round 1892**：**回扫「没有机制」的错记：找到 3 处其实早就有机制（并写清查过但不算的）**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1891**：**判定表搬到用户文档：README 新增「哪些值会写成数字，哪些保留原样」7 行**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×5（最近 2026-12-16 21:35，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `99b09ba29 docs(bugs): three of the 没有机制 rows were wrong, and the guards already existed`
- `e7ba29158 docs(readme): before the export, the reader can tell which columns will sum`
- `e4cd13860 fix(xlsx): NaN and INF can no longer become numeric cells, and the lookalike table is written down`
- `c7418f402 test(docs): the readme's three promises about the exported workbook are now executable`
- `627078d4e test(guards): the half-refresh class now has a guard instead of a resolution`
- `77e80e106 docs(bugs): the two weeks sorted by the shape of the symptom, with one honest gap per class`
- `263a516ba docs(refresh): every refresh action now carries a number, and the table closes with what went wrong`
- `f9aa50e0e fix(ui): the folder-health rescan now drops sheets that no longer exist from the selection`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
