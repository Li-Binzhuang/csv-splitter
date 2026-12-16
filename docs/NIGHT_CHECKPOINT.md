# csvx 夜间检查点（2026-12-17 06:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1902**：**18 笔后第一次完整门禁：红在 workflow（夹具不干净，不是代码）→ 清理后 `gate passed` 290 s**, chore, accepted
  - 证据：二、**完整 gate 复跑 `passed`，耗时 290 s**（`tests` 111 s、`ui-e2e` 69 s、`install-offline` 8.9 s、`workflow` 8.8 s）
  - 证据：三、新增回归 `a_stale_journal_refuses_the_write_and_names_the_way_out`；`serve` **231 passed**（原 230 + 1）
  - 证据：二、新增 `crates/cli/tests/export_claims.rs`（**3 passed**）：①「首行固定不动」→ 60 行表断言 `state="frozen"`；
- **Round 1901**：**夜间收工单写进接力块三行：补了什么 / 用户能感到什么 / 明早做什么 + 白天拍板什么**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1900**：**排序/筛选后选中项跟随行号实测为真（`berlin,20` → 排序后高亮 `paris,10`），已修成清空+提示**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×6（最近 2026-12-17 06:31，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `638dee13c fix(ui): discarding a stale journal now says "cannot be undone" and asks twice, because one misclick beside "keep applying" lost the edits`
- `02e20492a chore(gate): wipe the fixture dir before each run, so a leftover journal cannot fake a stale-table 409`
- `bff505fb2 docs(progress): the three handover lines become a night shift report`
- `7da79de41 fix(ui): sorting clears the selection, because row 2 is no longer the record it was`
- `44efe4d8b fix(ui): a re-read keeps the reader where they were, because a refresh is not a navigation`
- `4fcdb1c9d fix(ui): a re-read only jumps to the top when the listing really reordered, so an unchanged directory keeps the reading position`
- `873be9d74 docs(exits): the banner has exactly two buttons, ordered safe before irreversible, and the rest is guidance`
- `ee5162698 fix(ui): the stale banner now says to export first, because discarding cannot be undone`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
