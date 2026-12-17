# csvx 夜间检查点（2026-12-17 16:09）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1921**：**`gate` 收口：文件级「用户指定输出路径」全部默认拒绝；`WRITE_TARGETS` 只剩目录类**, fix, accepted
  - 证据：三、**测试** `gate_refuses_to_overwrite_like_the_other_writers`（拒绝时无 note、`--overwrite` 有 note）；`cli` **567 passed**；clippy 干净、**完整 gate passed**
  - 证据：二、**回归**：`extract_allows_an_existing_directory_but_refuses_same_name_files`（目录里有 `unrelated.txt` 不动 / 同名拒绝 / `--overwrite` 替换）；`cli` **566 passed**、clippy 干净
  - 证据：一、**形态查清**：`.aoci/transactions/scope-0a79f0ab4aa589190dbfa7fc.json`（12-04 的 scope 事务，exclude→observe `exportbytes.test.mjs`）；
- **Round 1920**：**`extract` 对齐目录规则（目录可存在、同名文件拒绝）；清单收窄到「只剩 gate」——不是三个**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1919**：**提案三行自检并补「分层撤退表」；接力块第一行改成「等你批提案」；43 笔收工**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×10（最近 2026-12-17 16:08，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `bc54a1263 docs(progress): the handover counted forty-three while the day was fifty`
- `25463b13c fix(fmt): the two files the formatter had left behind, and the handover that now numbers correctly`
- `afa44c920 fix(cli): extract follows the directory rule instead of inventing a third policy`
- `4b97a039d docs(progress): extract writes into a directory, so it needs its own policy before it can join the file-level writers`
- `a414334c2 fix(cli): chart -o refuses to overwrite an existing cache file unless --overwrite`
- `f4b33e44e fix(cli): report -o refuses to overwrite an existing report unless --overwrite`
- `b595fbb30 fix(cli): merge -o refuses to overwrite an existing joined table unless --overwrite`
- `2b68fe9e4 docs(aoci): the proposal now answers "which step failed, where does it go back to", and the relay leads with it`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
