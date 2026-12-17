# csvx 夜间检查点（2026-12-17 14:01）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1917**：**回滚的数字风险查清：baseline 在 12-04 后被改过 3 次，回滚是不对称减法 → 应走迁移**, docs, accepted
  - 证据：一、**形态查清**：`.aoci/transactions/scope-0a79f0ab4aa589190dbfa7fc.json`（12-04 的 scope 事务，exclude→observe `exportbytes.test.mjs`）；
  - 证据：一、**完整 gate 复跑 `passed`**（收工前最后一次；`tests` 约 122 s、`ui-e2e` 约 69 s、其余各 ~8–10 s）
  - 证据：三、**测试**：新增 `convert_refuses_to_overwrite_like_the_other_writers`（拒绝时断言**没有** note）；19 个既有 xlsx 测试改为显式 `--overwrite`；
- **Round 1916**：**执行 `aoci scope resume`：被 `managed_scope_source_guard_snapshot_changed` 拒绝；原因就是我们测到的漂移**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1915**：**挡住 AOCI 的东西写成三行卡片：具体对象 + 一条 resume 命令 + 已 30% 漂移的代价**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×8（最近 2026-12-17 12:35，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `49196e277 docs(queue): resume was tried and refused, so the AOCI card now carries the exact error and the two paths that need a decision`
- `0a9dc8380 docs(queue): the thing blocking AOCI maintenance is now a card with an object, a command and a cost`
- `8c5737d99 docs(progress): concat is closed, and AOCI maintenance is blocked by an unresolved recovery scope rather than being unnecessary`
- `78e37aa9f fix(cli): concat no longer replaces an existing output unless told to`
- `db510e440 docs(progress): the final gate is green and the handover points at one mechanism instead of another patch`
- `27135dad8 docs(write-targets): the one place the refusal might be too strict, written down while it is still fresh`
- `884c55f9d docs(write-targets): the six unchecked writers now have a decision each, and none of them is blank`
- `f41215922 fix(cli): convert refuses to overwrite unless told to, and no longer says it is overwriting while refusing`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
