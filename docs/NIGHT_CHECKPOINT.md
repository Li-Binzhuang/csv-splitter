# csvx 夜间检查点（2026-12-10 14:03）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1790**：`ui-e2e` 的 74.9 s 定位到具体脚本：**计时进日志**, ci, accepted
  - 证据：**notice 14s · range 8s · names 8s · freeze 8s · focus 8s · pivot 7s · values 7s · exportcolumns 5s · palette 5s · tabs 3s**（合计 ≈73 s）
  - 证据：现在 10 个全部走 `run_checked_e2e`（计时 + 失败时打印 `^FAIL` 行）
  - 证据：验收：`bash scripts/dev.sh gate` → **`== gate passed ==`**、**33 段**；`python3 scripts/check_gate_times.py` → **`gate_times=ok stages=33 total=282.5s budget=300.0s`**；
- **Round 1789**：`区 O33` 关门：全量 gate 33 段 **282.5 s / 预算 300 s**——余量只剩 17.5 s, ci, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1788**：`check_freeze_e2e` 2/8 → 8/8 并接线：几何量不再写死, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×1（最近 2026-12-10 13:34，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O38
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `78a37524 ci(gate): the full gate fits its budget by 17 seconds, and ui-e2e is why that matters`
- `8d5df261 test(e2e): the freeze script asks the sheet how many columns it has`
- `19a425a5 test(e2e): the names script compares the tab path, not the whole label`
- `f66d0cdb test(e2e): one shared fixture default, and a guard on the shape that caused three failures`
- `3f946118 docs: note that the values fix is committed locally and waiting on the network`
- `174b4fa7 test(e2e): the values script defaulted to a fixture the gate does not have`
- `d7b056bf fix(e2e): the range script reads its bounds from the dialog, not from constants`
- `7848f0e6 test(e2e): second audit batch — one wires in, two are measured failures`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
