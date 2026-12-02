# csvx 夜间检查点（2026-12-02 12:23）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1504**：区 IM 像素基线进 gate，feat, accepted
  - 证据：`scripts/check_visual_e2e.mjs --update` 重定基线，复跑 **2/2** 通过、`frozen-divider` 差异 **0.01%**
  - 证据（待核）：验收：全量 gate 新增 `ui-visual` 阶段实测 **`== ui-visual ok (12.3s) ==`**，`2/2 visual checks passed`，整轮 **`== gate passed ==`**
  - 证据（待核）：报 8.54% / 6.65% 的"回归"
- **Round 1503**：区 IL 跳过要留痕，feat, accepted
  - 证据：验收：`python3 scripts/lib/gate_skips.py --self-test` **7/7**（记录/分阶段统计/一行摘要/历史上限 50）
- **Round 1502**：区 IK 阶段集合变了，基线自己说怎么办，fix, accepted
  - 证据：验收：`python3 scripts/check_gate_times.py --self-test` **9/9**
  - 证据：现在输出 `added: ui-e2e (17.64s)` / `gone: …`，并直接给出更新命令
  - 证据：`skipped-stage` 再跑 `python3 scripts/check_gate_times.py --update`，`ui-e2e` 被记录、`skipped-stage` 仍保留（26 条），证明跳过的阶段不会丢基线

证据计数：可核查 5 条 / 待核 2 条
证据趋势：当前 29%，上次 0% ↑，近 24 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `0e6c8218 docs(aoci): index the skip ledger`
- `1c1cf0b0 test(gate): a skipped stage leaves a trace`
- `c850f81b docs(aoci): index the structural timing report`
- `7b9b1aaf chore(gate): tell a new stage apart from a slower one`
- `c868d174 docs(aoci): index the browser gate stage`
- `014f87a2 test(gate): open a browser before calling the gate passed`
- `c955b1ed docs(aoci): index the guarded stack cleanup`
- `2fcb4c18 test(frontend): never kill a pid that is no longer the one we started`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
