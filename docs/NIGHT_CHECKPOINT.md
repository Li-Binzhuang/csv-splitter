# csvx 夜间检查点（2026-12-17 11:06）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1911**：**写路径普查：六个 CSV 写出命令统一「同名默认拒绝」；`docs/WRITE_TARGETS.md` 成表**, fix, accepted
  - 证据：三、**测试**：`export_refuses_to_overwrite_an_existing_file`、`export_overwrites_when_told_to` 两条新钉；`cli` **558 passed**；
  - 证据：新增纯函数 `frontend/src/lib/disabledreason.ts`（`busyReason` / `columnsReason`，1 条测试）；前端 **1110 passed**
  - 证据：三、**测试**：`a_same_content_rewrite_keeps_editing_allowed`、`a_journal_pointing_at_a_missing_column_is_refused`；`serve` **232 passed**；
- **Round 1910**：**CLI 导出同名不再静默覆盖：默认拒绝 + 提示 `--overwrite`；裁决落地**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1909**：**导出之后「文件在哪」：完成行现在带文件名与「在浏览器的下载文件夹」；CLI 同名静默覆盖记队列**, fix, accepted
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

- `b1208ace8 fix(cli): filter -o refuses an existing output unless --overwrite is given`
- `968525ced fix(cli): exporting to a path that already exists is refused unless --overwrite is given`
- `e27b2a1a5 fix(ui): a finished export says which file it wrote and where it went`
- `2a7587e36 fix(ui): the reasons on grey buttons are now certain, and readable without hovering`
- `9ba0fc46b fix(ui): the most-used toolbar buttons now say why they are grey`
- `6878c5480 fix(serve): rows inserted by the journal are not a conflict, so the check stops blocking legitimate edits`
- `3e1fd93d7 docs(bugs): refusal must be certain, warning may be uncertain, and a refusal owes the reader a built exit`
- `716894ad7 docs(progress): the handover keeps the field name the guard requires`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
