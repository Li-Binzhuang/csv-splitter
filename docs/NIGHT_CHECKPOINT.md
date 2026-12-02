# csvx 夜间检查点（2026-12-02 10:12）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1482**：区 HR 证据计数的趋势，feat, accepted
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **18/18**（新增趋势上升/下降/首条/重复轮更新 4 条）
  - 证据：`scripts/check_night_checkpoint.py --self-test` **11/11**（新增历史落后/历史缺失 2 条，且不再依赖真实文件）
  - 证据：真实生成：`证据计数：可核查 6 条 / 待核 3 条`、`证据趋势：当前 33%，近 1 次最高 33%`、`night_checkpoint=current`
- **Round 1481**：区 HQ 待核证据的收敛指标，feat, accepted
  - 证据：待核占比 > 50% 即报 `most evidence is unverified: M of K lines name no test` 并退出 1
  - 证据：「writer 自测 13/13」「前端 621/621」这类改写为带脚本/命令的形式，变成 **7 / 2**（`night_checkpoint=current`）
  - 证据（待核）：首次真实跑就红：`可核查 4 条 / 待核 5 条` —— 说明这条指标当场有效，随后把最近三轮里
- **Round 1480**：区 HK 证据要能对上测试名，feat, accepted
  - 证据：否则报 `round N has only unverified numbers (nothing names a test)`
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **13/13**（新增：命名测试算可核查、`耗时 1172 ms` 算待核、脚本路径算可核查）
  - 证据：`scripts/check_night_checkpoint.py --self-test` **8/8**（新增「只有裸数字」一档）

证据计数：可核查 8 条 / 待核 1 条
证据趋势：当前 11%，上次 33% ↓，近 2 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HN 组件内状态逻辑的纯函数化清单
- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `ba101901 docs(checkpoint): keep the evidence counts so the trend is visible`
- `2befb8f2 docs(progress): note the tcp-ok but ssh-timeout retest`
- `6ca8e47f docs(aoci): index the evidence counter`
- `01a257c5 docs(progress): record the timed-out push verbatim`
- `8bdb5ddd docs(checkpoint): count the evidence that names a test, and fail when most does not`
- `1297709c docs(aoci): index the named-evidence rule`
- `650e1bcf docs(checkpoint): separate evidence that names a test from a number alone`
- `8b6b1f51 docs(aoci): index the build-stamped baselines`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
