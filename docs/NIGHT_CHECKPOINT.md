# csvx 夜间检查点（2026-12-18 00:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1941**：**门禁偶发红的第二次同形：search 夹具 /tmp 路径 pid+纳秒在并行线程可能撞名；加进程内序号，三遍全绿**, test, accepted
  - 证据：三、**三遍连跑全绿**：`cargo test -p csvx-core --features sql` → **977 / 977 / 977 passed**；完整 gate passed（`tests-sql ok 7.4s`）
  - 证据：`docs` 25 passed、clippy 干净、**完整 gate passed**（`tests-sql` 首跑撞上 `/tmp` 上的一处 flaky search fixture，retry 阶段通过）
  - 证据：二、`scripts/check_probe_latency.py`（gate 阶段 `probe-latency`）：自起 serve，量 3 行 / 200k 无索引 / 200k 建 `.idx` 后三档；
- **Round 1940**：**`756 µs` 判为「不稳定」：冷启动 3.09 ms vs 预热后 83–91 µs；加预热、只保 2ms 上界**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1939**：**C 类：实测值有了一条命令 + 自动比对；复核还纠正了一处文档断言（「与表大小无关」漏了前提）**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×27（最近 2026-12-18 00:32，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O41
- [ ] 区 O42
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `e2b7a5da1 fix(grid): a re-read only clamped the old pixel position, so a shorter sheet stopped mid-table instead of at the top`
- `22248dce1 test(search): two parallel test threads could mint the same fixture dir inside one microsecond`
- `533638b06 test(xlsx): the width-estimation number is unstable, so time it after a warm-up and keep only the upper bound`
- `659f234f9 test(bench): the /sheet probe latency is re-measured every gate, and the correction it found`
- `45d9973c7 test(e2e): a live cell draft survives the focus probe — measured, with the gap it also revealed`
- `24ee8dc2c fix(messages): the allowlist goes to zero and is deleted; the guard now rejects any English failure sentence`
- `040f787d0 docs(progress): round 1848 — the empty undo stack is pinned, and the two dead mappings are not dead`
- `022af3fa3 test(serve): an empty undo/redo stack says the state and the next step`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
