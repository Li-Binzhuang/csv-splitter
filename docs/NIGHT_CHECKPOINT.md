# csvx 夜间检查点（2026-12-11 17:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1831**：体检补上第三类脏：**「同一个值几种写法」，顺手修掉一个会筛错行的 bug**, feat, accepted
  - 证据：点这句 → 网格 **28 → 9 行**（` paris` 那一组）；`frontend/tests/variants.test.mjs` **4 passed**；`health.test.mjs` **14 passed**；前端套件 **1024/1024**
  - 证据（待核）：验收：真机（脏表）体检现在 **4 句**，其中 **`「city」有 3 种写法其实是同一个值（前后空格 / 全角，共 23 行）`**；
- **Round 1830**：`/lookup` 是**唯一不吭声的写盘接口**：重跑静默覆盖, fix, accepted
  - 证据：第二次 **`已生成 orders-lookup.csv（覆盖了上一次的同名结果）：25 / 30 …`**；`lookupreport.test.mjs` **5 passed**；前端套件 **1019/1019**
  - 证据（待核）：验收：真机连续跑两次同一次关联——第一次 **`已生成 orders-lookup.csv：25 / 30 行匹配上，5 行没有匹配（显示 #N/A）`**；
- **Round 1829**：跨表引用：**「5 行没有匹配」有名有姓、并能点过去**——后端 summary 原来被丢掉, feat, accepted
  - 证据：`frontend/tests/lookupreport.test.mjs` **3 passed**；前端套件 **1018/1018**；`cargo test -p csvx-cli --test docs` **25 passed**
  - 证据（待核）：验收：真机（`orders.csv` 30 行 / 3 行错 id / 2 行空键 + `customers.csv` 20 行）5 步 / 4.2 s 生成 `orders-lookup.csv`；
  - 证据（待核）：对话框给出 **`已生成 orders-lookup.csv：25 / 30 行匹配上，5 行没有匹配（显示 #N/A）`** + 两个按钮；

证据计数：可核查 3 条 / 待核 4 条
证据趋势：当前 57%，上次 62% ↓，近 30 次最高 78%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-11 10:23，baseline was measured on Chrome/158.0.8127.108, this machine runs Chrome/159.0.8154.59）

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

- `224408614 fix(lookup): the one writer that replaced a file without saying so`
- `03e06044d docs(progress): say that the push is still waiting on the network`
- `21f01bd2b feat(lookup): name the rows that found no partner, and let one click show only them`
- `4f289302b feat(lookup): say how many rows found no partner, and offer the filter that shows them`
- `7392e6a3f docs(lookup): walk the vlookup flow with a fixture that has unmatched keys`
- `ddae2b195 fix(stats): the export says where the file goes, because it does not go where the others go`
- `0af910345 fix(stats): thirteen actions in this panel did something without saying so`
- `b6b8b40cd feat(stats): the health findings as a paragraph you can paste to a colleague`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
