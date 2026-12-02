# csvx 夜间检查点（2026-12-02 12:08）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1502**：区 IK 阶段集合变了，基线自己说怎么办，fix, accepted
  - 证据：验收：`python3 scripts/check_gate_times.py --self-test` **9/9**
  - 证据：现在输出 `added: ui-e2e (17.64s)` / `gone: …`，并直接给出更新命令
  - 证据：`skipped-stage` 再 `--update`，`ui-e2e` 被记录、`skipped-stage` 仍保留（26 条），证明跳过的阶段不会丢基线
- **Round 1501**：区 IJ 浏览器 E2E 进 gate，feat, accepted
  - 证据：验收：全量 gate 新增 `ui-e2e` 阶段实测 **`== ui-e2e ok (17.6s) ==`**，整轮 **`== gate passed ==`**（exit=0）
  - 证据：耗时表里它排第二（`111.04s tests` 之后、`17.64s ui-e2e`）
  - 证据：跑 `test:notice`（**4/4**）、`trap` 里无论成败都 `down`——实测结束后三项全 down，不留进程
- **Round 1500**：区 II 让栈不留下说不清的进程，feat, accepted
  - 证据：验收：`node frontend/scripts/e2e_stack.mjs --self-test` **5/5**（csvx serve / 静态服务 / 我们的 Chrome 判为「是我们的」，`nc`、`postgres` 判为不是）
  - 证据：全流程复跑：`e2e:up` → notice E2E **4/4** → `e2e:down` → `e2e:status` 三项全 down

证据计数：可核查 8 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 22 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IL gate 的跳过要能被统计
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `c868d174 docs(aoci): index the browser gate stage`
- `014f87a2 test(gate): open a browser before calling the gate passed`
- `c955b1ed docs(aoci): index the guarded stack cleanup`
- `2fcb4c18 test(frontend): never kill a pid that is no longer the one we started`
- `e58f4699 docs(aoci): index the E2E stack controller`
- `8315ca94 test(frontend): one command brings the E2E stack up and down`
- `6210cd10 docs(aoci): index the preflight advice`
- `2f2a2f47 test(frontend): make the E2E preflight say what to actually run`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
