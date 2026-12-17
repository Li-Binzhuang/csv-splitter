# csvx 夜间检查点（2026-12-17 21:43）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1935**：**清掉 4 条具名英文债务：by / insert / copy / drop，清单 16→12**, fix, accepted
  - 证据：三、docs 25 passed、`message_rules=ok checked=20 allowlisted=16`
  - 证据：三、gate 新增阶段 `run_stage message-rules`；**完整 gate passed**（`message_rules=ok checked=22 allowlisted=18`）
  - 证据：「检查这个文件的权限，或用文件的所有者账号打开」（`errors.ts` 422 分支 + `frontend/tests/errors.test.mjs`）
- **Round 1934**：**「一个数字只有一个来源」进 gate（`doc-counts`），三条注入实测必红；4 个数字各自的来源写成表**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1933**：**一页纸操作手册：写路径 + 拒绝覆盖 + 五条失败消息 + 守卫；顺带把 18→16 的数字改对**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×20（最近 2026-12-17 21:43，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `07eadde5d test(counts): every repeated number names one source, and three stale copies fail the gate`
- `e5a6e626b docs(progress): the handover field is «明天第一件事» again, with the proposal first and the night's debt cleanup second`
- `e29534e84 docs(rules): one page that a first-time reader can follow, covering write paths and failure messages`
- `e8ec91914 docs(progress): the round ran 20:30-20:37, and the ledger now says so`
- `cd07c2b8d fix(messages): undo and redo say the state in Chinese, and redo with no history says what to do next`
- `ef7231762 test(message-rules): the guard's self-test now names which rule broke, and the night sheet carries the round`
- `3e56bfe26 test(message-rules): the guard's reasons are asserted, and the allowlisted debt is required to stay green`
- `8ec89b29b docs(message-rules): eighteen acknowledged debts get names, and the guard says what it cannot see`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
