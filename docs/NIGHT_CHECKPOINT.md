# csvx 夜间检查点（2026-12-17 18:23）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1926**：**收工：次序句写进表顶；数字纠正——昨天 9833e97d4 已是第 59 笔，接力块却写 58**, docs, accepted
  - 证据：四、**测试** `split_refuses_to_overwrite_like_the_other_writers`、`convert_all_sheets_refuses_same_name_csvs_in_an_existing_directory`；`cli` **570 passed**、docs 25、clippy 干净、**完整 gate passed**
  - 证据：二、**完整 gate 再跑一次 `passed`**（今天第 51 笔后又动过 `gate.rs`；CLI 已到 **567**）
  - 证据：三、**测试** `gate_refuses_to_overwrite_like_the_other_writers`（拒绝时无 note、`--overwrite` 有 note）；`cli` **567 passed**；clippy 干净、**完整 gate passed**
- **Round 1925**：**收工：58 笔后完整 gate passed；接力块更新为 58 笔并记下「顺序该改的一点」**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1924**：**最后两处收口：`split` 单文件规则、`convert --all-sheets` 目录规则；类别开口清零**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×13（最近 2026-12-17 18:05，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `9833e97d4 docs(progress): fifty-eight commits, a green gate, and the one ordering decision that would have saved a loop`
- `777e982b8 docs(progress): the two closures are committed locally, but the push is waiting on the network`
- `1ea5e5bf6 fix(cli): split and convert --all-sheets take the rules their output shapes call for`
- `d5e7de6b9 docs(write-targets): every row now states what it actually writes, and the two misjudgements are recorded`
- `b40dfeca5 docs(progress): round 1845 — partition was never a directory class, so it closed in one step`
- `b248ea0f4 fix(cli): partition writes one archive, so a rerun now refuses instead of replacing it`
- `cced8b4a4 docs(write-targets): one sentence at the top so the next reader does not have to count rows`
- `64f765539 fix(cli): gate is the last file-level writer to refuse a duplicate, so that class is now fully closed`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
