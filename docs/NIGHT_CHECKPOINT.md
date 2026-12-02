# csvx 夜间检查点（2026-12-02 10:55）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1490**：区 HZ gate 阶段计时，feat, accepted
  - 证据：`== stage selftest failed after 0.0s ==` + 已跑段耗时表）
  - 证据（待核）：成功时打印 `== name ok (1.2s) ==`，失败时打印耗时**并立刻输出汇总**再退出
  - 证据（待核）：实测全量 gate（exit=0）最慢三段：**tests 116.25s**、install-offline 9.34s、install-selfcheck 8.51s
- **Round 1489**：区 HY 端点探测进 gate，feat, accepted
  - 证据：自测模式 **4 条**、`scripts/check_endpoints.py --api http://127.0.0.1:PORT` 可指向已有服务
  - 证据：`scripts/dev.sh gate` 新增 `endpoints` 阶段，实测 `== endpoints ok ==`，全量 **`== gate passed ==`（exit=0）**
- **Round 1488**：区 HX 前端源码也用同一份端点清单，feat, accepted
  - 证据：验收：`frontend/tests/paths.test.mjs` **3/3**（生成副本与清单逐条一致、常用路径值正确、路径唯一且全部以 `/` 开头）
  - 证据：`check_filteredit_e2e` **71/71**、`check_notice_e2e` **4/4**
  - 证据（待核）：前端 **628/628**

证据计数：可核查 5 条 / 待核 3 条
证据趋势：当前 38%，上次 12% ↑，近 10 次最高 38%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IA gate 耗时进基线
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `a03e0c3b chore(gate): time every stage and print the slow ones first`
- `18db0909 docs(aoci): index the endpoint probe stage`
- `a3134421 test(gate): ask a real serve about every path the app uses`
- `4b78a4a1 docs(aoci): index the shared path names`
- `2ba15da7 refactor(frontend): name the API paths once, from the shared manifest`
- `6cf73169 docs(aoci): index the endpoint manifest`
- `48f4cfaf test(scripts): keep every HTTP path in one manifest the server can confirm`
- `0915d65f docs(aoci): index the self-testing preflight`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
