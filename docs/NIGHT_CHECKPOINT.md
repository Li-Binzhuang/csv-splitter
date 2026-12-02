# csvx 夜间检查点（2026-12-02 11:59）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1500**：区 II 让栈不留下说不清的进程，feat, accepted
  - 证据：验收：`node frontend/scripts/e2e_stack.mjs --self-test` **5/5**（csvx serve / 静态服务 / 我们的 Chrome 判为「是我们的」，`nc`、`postgres` 判为不是）
  - 证据：全流程复跑：`e2e:up` → notice E2E **4/4** → `e2e:down` → `e2e:status` 三项全 down
- **Round 1499**：区 IH 一条命令起停 E2E 三件套，feat, accepted
  - 证据：用其中一组跑 `npm run test:notice` **4/4**
- **Round 1498**：区 IG 预检把话说到能照着做，feat, accepted
  - 证据：验收：`node scripts/lib/preflight.mjs --self-test` **10/10**（新增「连接被拒要说人话」一条）
  - 证据：实测：`npm run test:notice` 在服务缺失时打印三行针对性建议
  - 证据（待核）：补上 `CSVX_NOTICE_API=http://127.0.0.1:8808` 后 **4/4** 通过

证据计数：可核查 5 条 / 待核 1 条
证据趋势：当前 17%，上次 33% ↓，近 20 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IJ 前端 E2E 跑进 gate
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `2fcb4c18 test(frontend): never kill a pid that is no longer the one we started`
- `e58f4699 docs(aoci): index the E2E stack controller`
- `8315ca94 test(frontend): one command brings the E2E stack up and down`
- `6210cd10 docs(aoci): index the preflight advice`
- `2f2a2f47 test(frontend): make the E2E preflight say what to actually run`
- `a38daba7 docs(aoci): index the bundle freshness check`
- `549a5ab7 test(frontend): refuse to test a bundle older than its sources`
- `66affe49 docs(aoci): index the freshness checks`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
