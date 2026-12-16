# csvx 夜间检查点（2026-12-17 03:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1895**：**把失败消息的四条写法固定下来，每条挂真实例子（不写「应该怎样」）**, docs, accepted
  - 证据：二、新增 `crates/cli/tests/export_claims.rs`（**3 passed**）：①「首行固定不动」→ 60 行表断言 `state="frozen"`；
  - 证据：二、**机制（可挡住下一个实例）**：`frontend/tests/guards.test.mjs` 新增两条——①`onClick` 里出现 `refreshMeta` 就失败（只允许出错「重试」一处）；
  - 证据：三、**反向验证**：把年龄行按钮改回 `refreshMeta` 跑 `npm test` → **`发现 2 处 onClick 里直接调 refreshMeta`**；还原后 **1101 passed**
- **Round 1894**：**修掉「假成功」：对不存在的列写 → 400 + 列名清单，一个字节不写**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1893**：**同名替换实测：编辑会落到错的表上；mtime 一旧连横幅都没有；对已消失的列写是「假成功」**, docs, accepted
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

- `380936329 docs(progress): the handover names the one cheap behaviour change left for tomorrow`
- `896dfab17 docs(bugs): the class page now names the mechanism for every row we closed, and only three honest gaps remain`
- `ee5ca34ee docs(bugs): four rules for failure messages, each with an example that already exists`
- `4ff485fa2 fix(serve): writing to a column that is not there is refused instead of succeeding silently`
- `e7fbbb786 docs(bugs): a same-name replacement puts edits on the wrong sheet, measured three ways`
- `99b09ba29 docs(bugs): three of the 没有机制 rows were wrong, and the guards already existed`
- `e7ba29158 docs(readme): before the export, the reader can tell which columns will sum`
- `e4cd13860 fix(xlsx): NaN and INF can no longer become numeric cells, and the lookalike table is written down`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
