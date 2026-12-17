# csvx 夜间检查点（2026-12-17 09:01）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1907**：**灰按钮也要说理由：136 处 disabled、100+ 无 title；先补最常用的筛选栏 + 预览导出**, fix, accepted
  - 证据：新增纯函数 `frontend/src/lib/disabledreason.ts`（`busyReason` / `columnsReason`，1 条测试）；前端 **1110 passed**
  - 证据：三、**测试**：`a_same_content_rewrite_keeps_editing_allowed`、`a_journal_pointing_at_a_missing_column_is_refused`；`serve` **232 passed**；
  - 证据：二、**完整 gate 复跑 `passed`，耗时 290 s**（`tests` 111 s、`ui-e2e` 69 s、`install-offline` 8.9 s、`workflow` 8.8 s）
- **Round 1906**：**拒绝路径逐条体检（14 个），只修最危险一处：journal 自己插入的行被误判「不存在」**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1905**：**把「拒绝要确定」写成三条判据（各挂真例子）；并核对陈旧横幅仍在、仍带依据**, docs, accepted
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

- `6878c5480 fix(serve): rows inserted by the journal are not a conflict, so the check stops blocking legitimate edits`
- `3e1fd93d7 docs(bugs): refusal must be certain, warning may be uncertain, and a refusal owes the reader a built exit`
- `716894ad7 docs(progress): the handover keeps the field name the guard requires`
- `eb7c07d5b fix(serve): a stale journal only blocks writes when its edits point at columns or rows this sheet never had`
- `715c9b134 docs(queue): an honest reservation about last night's stale-journal refusal`
- `7c0be0c00 docs(progress): the three lines a morning reader needs, with tonight's lesson folded in`
- `15b120609 chore(gate): the workflow fixture starts clean, and the full gate is green again at 290 seconds`
- `638dee13c fix(ui): discarding a stale journal now says "cannot be undone" and asks twice, because one misclick beside "keep applying" lost the edits`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
