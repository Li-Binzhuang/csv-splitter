# csvx 夜间检查点（2026-12-17 20:24）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1931**：**把 18 条英文债务摊开 + 守卫自述「它会漏什么」**, docs, accepted
  - 证据：三、gate 新增阶段 `run_stage message-rules`；**完整 gate passed**（`message_rules=ok checked=22 allowlisted=18`）
  - 证据：「检查这个文件的权限，或用文件的所有者账号打开」（`errors.ts` 422 分支 + `frontend/tests/errors.test.mjs`）
  - 证据：四、**判据**：回归 `http_path_failures_speak_one_chinese_sentence_across_routes`；`serve` **234**、`cli` 571、docs 25、clippy 干净、**完整 gate passed**
- **Round 1930**：**失败消息五条规则 → 可执行守卫（gate 新阶段 `message-rules`），注入坏文案必红**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1929**：**第五条失败消息规矩 + 前端显示实测（发现消息与 hint 粘成一句、422 通用 hint 误用于权限）**, docs/frontend, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×17（最近 2026-12-17 20:07，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `f14a2e484 test(scripts): the five failure-message rules now fail the build, and two injected bad sentences prove it`
- `1c9780352 fix(ui): separate the error message from its hint, and give permission failures their own next step`
- `9a3b1a50f docs(progress): say that commits are unpushed instead of how many, because the count moves with every note`
- `8d5043b59 docs(progress): the second message layer is committed, and the push waits on the network again`
- `e73f920ab fix(serve): HTTP path failures speak one Chinese sentence, and only OS errors are translated`
- `2581f8ec6 docs(progress): the count is now anchored to a commit instead of a number that moves with every fix`
- `53b906de0 docs(progress): the handover mixed two sessions' lines, so it now reads as one state`
- `96274f1d7 fix(cli): a missing input file is now named in one Chinese sentence by all eleven commands`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
