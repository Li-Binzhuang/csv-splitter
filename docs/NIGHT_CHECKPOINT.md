# csvx 夜间检查点（2026-12-02 11:41）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1497**：区 IF 前端 dist 新鲜度，feat, accepted
  - 证据：`npm run test:notice` **4/4**（对着重建后的包跑）
  - 证据（待核）：自测 **9/9**（新增「旧包要报」「重建后放行」两条），`npm run check:dist` 静态检查
- **Round 1496**：区 IE 构建产物新鲜度检查，feat, accepted
  - 证据：验收：`scripts/check_build_freshness.py --self-test` **4/4**
  - 证据（待核）：用新 release 跑压测 **2364 次写 / 4812 次读、零不一致**（顺带独立复核上一轮修复）
- **Round 1495**：证据抽取器补上中文单位，fix, accepted
  - 证据：补上 `秒|毫秒|分钟|次|对|倍` 后：`证据计数` 从 **1/4** 变成 **5/4**，守卫转绿（`night_checkpoint=current`）
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **21/21**（新增「中文单位也算证据」一条）
  - 证据（待核）：「40 秒 / 4012 次写 / 11758 对读值」——于是这些句子全被当成"没有数字"，检查点被迫标成「待核」并且守卫判红

证据计数：可核查 4 条 / 待核 3 条
证据趋势：当前 43%，上次 38% ↑，近 17 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IG 前端 E2E 的服务默认值
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `66affe49 docs(aoci): index the freshness checks`
- `47ebec67 feat(scripts): refuse to trust a binary older than its sources`
- `13bca82f docs(aoci): index the stress harness and the unit-aware extractor`
- `537d48f9 fix(scripts): count Chinese units as evidence, and stress the build that was just made`
- `1d484fb7 docs(aoci): index the stress harness and the reopened race`
- `d5c51b27 test(serve): a stress harness that reproduces the lost-edit race`
- `56579ee5 docs(aoci): index the pinned pager key`
- `ba47b137 fix(serve): key the pager cache to the operations it was built from`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
