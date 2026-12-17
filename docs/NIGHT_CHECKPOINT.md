# csvx 夜间检查点（2026-12-17 18:42）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1927**：**失败消息第一层：11 条命令的「输入文件不存在」统一成一句中文，裸 errno 不再直接给人看**, fix, accepted
  - 证据：三、**改法**：`check_input_exists` 共享一句 `error: 找不到输入文件：<path>` + hint，11 条命令逐字相同；
  - 证据：四、**测试** `split_refuses_to_overwrite_like_the_other_writers`、`convert_all_sheets_refuses_same_name_csvs_in_an_existing_directory`；`cli` **570 passed**、docs 25、clippy 干净、**完整 gate passed**
  - 证据：二、**完整 gate 再跑一次 `passed`**（今天第 51 笔后又动过 `gate.rs`；CLI 已到 **567**）
- **Round 1926**：**收工：次序句写进表顶；数字纠正——昨天 9833e97d4 已是第 59 笔，接力块却写 58**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1925**：**收工：58 笔后完整 gate passed；接力块更新为 58 笔并记下「顺序该改的一点」**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×14（最近 2026-12-17 18:41，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `37a0b1024 docs(progress): replace an unmeasured frontend total with the two suites actually run`
- `c03d1039e docs(progress): round 1846 — two sentences for one age, and the note that was already stale`
- `a50c4ded9 fix(frontend): one phrase for "how long ago", shared by the status bar and the panel`
- `d1330b68a docs(progress): the ordering that prevents the loop, stated as an instruction rather than a memory`
- `9833e97d4 docs(progress): fifty-eight commits, a green gate, and the one ordering decision that would have saved a loop`
- `777e982b8 docs(progress): the two closures are committed locally, but the push is waiting on the network`
- `1ea5e5bf6 fix(cli): split and convert --all-sheets take the rules their output shapes call for`
- `d5e7de6b9 docs(write-targets): every row now states what it actually writes, and the two misjudgements are recorded`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
