# csvx 夜间检查点（2026-12-02 11:19）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1493**：区 IC 并发压测器：一跑就证明上一轮的修复还不够，feat+negative, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1492**：区 IB 间歇失败定位：真 bug 在 pager 缓存键，agent 测试是端口竞态，fix, accepted
  - 证据：验收：serve **201/201**（新增 `a_cached_pager_never_outlives_its_operations`）、agent **10/10**
  - 证据（待核）：写落在两次读之间时，用 39 条 ops 建的 pager 被存进「40 条」的键，下一个请求命中它 → 声称 40 次编辑却看到第 39 次的值
  - 证据（待核）：全量 gate **`== gate passed ==`**（`gate_times=ok stages=24 total=196.2s`）
- **Round 1491**：区 IA gate 耗时基线对比，feat, accepted
  - 证据：新出现的阶段单独报「new stage」，只有带 strict 参数（`python3 scripts/check_gate_times.py --strict`）才会让 gate 变红
  - 证据：基线由本轮真实跑出（24 段、合计 **178.9 秒**、最慢 `tests` 111.17s）
  - 证据：两处修正：`tests-retry` 归一化成 `tests`（否则一旦触发已知抖动就报「new stage」掩盖真回归）

证据计数：可核查 4 条 / 待核 2 条
证据趋势：当前 33%，上次 44% ↓，近 13 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 ID 计数与页面不同源的第二条路径
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IB 间歇失败定位（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `d5c51b27 test(serve): a stress harness that reproduces the lost-edit race`
- `56579ee5 docs(aoci): index the pinned pager key`
- `ba47b137 fix(serve): key the pager cache to the operations it was built from`
- `63b73ace docs(aoci): index the gate timing baseline`
- `7d8e04c5 docs(progress): name the script next to its strict flag`
- `0d64352b chore(gate): compare stage durations with a recorded baseline`
- `a8a84fe6 docs(aoci): index the timed gate`
- `a03e0c3b chore(gate): time every stage and print the slow ones first`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
