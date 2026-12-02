# csvx 夜间检查点（2026-12-02 11:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1495**：证据抽取器补上中文单位，fix, accepted
  - 证据：补上 `秒|毫秒|分钟|次|对|倍` 后：`证据计数` 从 **1/4** 变成 **5/4**，守卫转绿（`night_checkpoint=current`）
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **21/21**（新增「中文单位也算证据」一条）
  - 证据（待核）：「40 秒 / 4012 次写 / 11758 对读值」——于是这些句子全被当成"没有数字"，检查点被迫标成「待核」并且守卫判红
- **Round 1494**：区 ID 收尾：所谓「第二条路径」其实是压测器挑了个过期的 release 二进制，fix, accepted
  - 证据：验收：`scripts/stress_read_write.py` 指向 debug 包 40 秒 / 4012 次写 / 11760 次读 / 11758 对读值零不一致
  - 证据：验收：`scripts/stress_read_write.py` 指向 debug 包 40 秒 / **4012 次写 / 11760 次读 / 11758 对读值零不一致**
  - 证据（待核）：用 `CSVX_BIN=target/debug/csvx` 跑 **40 秒 / 4012 次写 / 11760 次读**
- **Round 1493**：区 IC 并发压测器：一跑就证明上一轮的修复还不够，feat+negative, accepted
  - 证据：验收：`scripts/stress_read_write.py` 对旧构建 10 秒内多次命中 `operations=613 implies V612`
  - 证据：验收：`scripts/stress_read_write.py` 对旧构建 **10 秒内多次**命中 `operations=613 implies V612`
  - 证据（待核）：反向验证（这次做成了）：把上一轮的键修复临时撤掉重新构建 → **10 秒内多次命中**

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 44% ↓，近 15 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IE 构建产物的新鲜度检查
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `537d48f9 fix(scripts): count Chinese units as evidence, and stress the build that was just made`
- `1d484fb7 docs(aoci): index the stress harness and the reopened race`
- `d5c51b27 test(serve): a stress harness that reproduces the lost-edit race`
- `56579ee5 docs(aoci): index the pinned pager key`
- `ba47b137 fix(serve): key the pager cache to the operations it was built from`
- `63b73ace docs(aoci): index the gate timing baseline`
- `7d8e04c5 docs(progress): name the script next to its strict flag`
- `0d64352b chore(gate): compare stage durations with a recorded baseline`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
