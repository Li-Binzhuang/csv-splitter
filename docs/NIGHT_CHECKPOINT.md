# csvx 夜间检查点（2026-12-02 11:46）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1498**：区 IG 预检把话说到能照着做，feat, accepted
  - 证据：验收：`node scripts/lib/preflight.mjs --self-test` **10/10**（新增「连接被拒要说人话」一条）
  - 证据：实测：`npm run test:notice` 在服务缺失时打印三行针对性建议
  - 证据（待核）：补上 `CSVX_NOTICE_API=http://127.0.0.1:8808` 后 **4/4** 通过
- **Round 1497**：区 IF 前端 dist 新鲜度，feat, accepted
  - 证据：`npm run test:notice` **4/4**（对着重建后的包跑）
  - 证据（待核）：自测 **9/9**（新增「旧包要报」「重建后放行」两条），`npm run check:dist` 静态检查
- **Round 1496**：区 IE 构建产物新鲜度检查，feat, accepted
  - 证据：验收：`scripts/check_build_freshness.py --self-test` **4/4**
  - 证据（待核）：用新 release 跑压测 **2364 次写 / 4812 次读、零不一致**（顺带独立复核上一轮修复）

证据计数：可核查 4 条 / 待核 3 条
证据趋势：当前 43%，上次 43% →，近 18 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IH 一份「跑 E2E 的三条命令」脚本
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `a38daba7 docs(aoci): index the bundle freshness check`
- `549a5ab7 test(frontend): refuse to test a bundle older than its sources`
- `66affe49 docs(aoci): index the freshness checks`
- `47ebec67 feat(scripts): refuse to trust a binary older than its sources`
- `13bca82f docs(aoci): index the stress harness and the unit-aware extractor`
- `537d48f9 fix(scripts): count Chinese units as evidence, and stress the build that was just made`
- `1d484fb7 docs(aoci): index the stress harness and the reopened race`
- `d5c51b27 test(serve): a stress harness that reproduces the lost-edit race`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
