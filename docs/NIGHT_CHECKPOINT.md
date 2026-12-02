# csvx 夜间检查点（2026-12-02 11:05）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1491**：区 IA gate 耗时基线对比，feat, accepted
  - 证据：新出现的阶段单独报「new stage」，只有带 strict 参数（`python3 scripts/check_gate_times.py --strict`）才会让 gate 变红
  - 证据：基线由本轮真实跑出（24 段、合计 **178.9 秒**、最慢 `tests` 111.17s）
  - 证据：两处修正：`tests-retry` 归一化成 `tests`（否则一旦触发已知抖动就报「new stage」掩盖真回归）
- **Round 1490**：区 HZ gate 阶段计时，feat, accepted
  - 证据：`== stage selftest failed after 0.0s ==` + 已跑段耗时表）
  - 证据（待核）：成功时打印 `== name ok (1.2s) ==`，失败时打印耗时**并立刻输出汇总**再退出
  - 证据（待核）：实测全量 gate（exit=0）最慢三段：**tests 116.25s**、install-offline 9.34s、install-selfcheck 8.51s
- **Round 1489**：区 HY 端点探测进 gate，feat, accepted
  - 证据：自测模式 **4 条**、`scripts/check_endpoints.py --api http://127.0.0.1:PORT` 可指向已有服务
  - 证据：`scripts/dev.sh gate` 新增 `endpoints` 阶段，实测 `== endpoints ok ==`，全量 **`== gate passed ==`（exit=0）**

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 38% ↓，近 11 次最高 38%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IB agent 测试的间歇失败
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `7d8e04c5 docs(progress): name the script next to its strict flag`
- `0d64352b chore(gate): compare stage durations with a recorded baseline`
- `a8a84fe6 docs(aoci): index the timed gate`
- `a03e0c3b chore(gate): time every stage and print the slow ones first`
- `18db0909 docs(aoci): index the endpoint probe stage`
- `a3134421 test(gate): ask a real serve about every path the app uses`
- `4b78a4a1 docs(aoci): index the shared path names`
- `2ba15da7 refactor(frontend): name the API paths once, from the shared manifest`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
