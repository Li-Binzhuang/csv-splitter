# csvx 夜间检查点（2026-12-11 13:02）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1821**：体检三句**点进去真的会缩小表格**；做不到的那句老实说做不到, feat, accepted
  - 证据：`frontend/tests/health.test.mjs` **7 passed**（新增「点进去会缩小表格，或明说做不到」）；前端套件 **1002/1002**；typecheck 通过
  - 证据（待核）：验收：真机（`messy.csv`）点「`city` 有 20 个空值」→ **网格行数 28 → 22**（视口内），筛选子句是菜单同款 `city empty`；
  - 证据（待核）：三、**两次测试写错夹具**（把正常分类 `Puebla 60 次` 当成重复），正好印证：重复提示必须给占比，否则读者也会误判
- **Round 1820**：体检摘要·第二步：采样视图**明说「列数不齐没查过」**, fix, accepted
  - 证据：`frontend/tests/health.test.mjs` **6 passed**（新增形状映射守卫）；前端套件 **1001/1001**
  - 证据（待核）：验收：真机（`messy.csv`：60 行 / 列数不齐 4 行 / city 空 20 个 / note 里 ok 45 次）——点 `统计面板` 后
  - 证据（待核）：**`这张表有 3 处需要看一眼`** + `4 行和表头的列数不一致（各列合计 4 处）` + `「city」有 20 个空值（33.3%）` + `「note」里「ok」出现 45 次（占 75.0%）`，**1 次点击、3.4 s**；
- **Round 1820**：体检摘要·判据验收：故意做坏的表，**1 次点击三句齐**且第一句真的出现, feat, accepted
  - 证据：`frontend/tests/health.test.mjs` **6 passed**（新增形状映射守卫）；前端套件 **1001/1001**
  - 证据（待核）：验收：真机（`messy.csv`：60 行 / 列数不齐 4 行 / city 空 20 个 / note 里 ok 45 次）——点 `统计面板` 后
  - 证据（待核）：**`这张表有 3 处需要看一眼`** + `4 行和表头的列数不一致（各列合计 4 处）` + `「city」有 20 个空值（33.3%）` + `「note」里「ok」出现 45 次（占 75.0%）`，**1 次点击、3.4 s**；

证据计数：可核查 3 条 / 待核 6 条
证据趋势：当前 67%，上次 56% ↑，近 30 次最高 67%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-11 10:23，baseline was measured on Chrome/158.0.8127.108, this machine runs Chrome/159.0.8154.59）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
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

- `331388ce5 fix(stats): the ragged line was missing, because analysis is not the sampled profile`
- `8c7d81628 fix(stats): a sampled view must say that ragged was not checked`
- `aab955a7f feat(stats): say what is wrong with the sheet, in three sentences`
- `f2638268e perf(e2e): tabs waits for the count it already checks`
- `2615e1242 perf(e2e): freeze waits for the sheet, not for a second`
- `3a81576ef perf(e2e): wait for the panel, not for the clock`
- `ff79ea691 fix(gate): one gate at a time, because two of them wait on each other's ports`
- `9a2975006 fix(gate): a hung test stage becomes a red in fifteen minutes, not an afternoon`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
