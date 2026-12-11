# csvx 夜间检查点（2026-12-11 12:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1820**：体检摘要·第二步：采样视图**明说「列数不齐没查过」**, fix, accepted
  - 证据：`frontend/tests/health.test.mjs` **6 passed**（新增形状映射守卫）；前端套件 **1001/1001**
  - 证据（待核）：验收：真机（`messy.csv`：60 行 / 列数不齐 4 行 / city 空 20 个 / note 里 ok 45 次）——点 `统计面板` 后
  - 证据（待核）：**`这张表有 3 处需要看一眼`** + `4 行和表头的列数不一致（各列合计 4 处）` + `「city」有 20 个空值（33.3%）` + `「note」里「ok」出现 45 次（占 75.0%）`，**1 次点击、3.4 s**；
- **Round 1820**：体检摘要·判据验收：故意做坏的表，**1 次点击三句齐**且第一句真的出现, feat, accepted
  - 证据：`frontend/tests/health.test.mjs` **6 passed**（新增形状映射守卫）；前端套件 **1001/1001**
  - 证据（待核）：验收：真机（`messy.csv`：60 行 / 列数不齐 4 行 / city 空 20 个 / note 里 ok 45 次）——点 `统计面板` 后
  - 证据（待核）：**`这张表有 3 处需要看一眼`** + `4 行和表头的列数不一致（各列合计 4 处）` + `「city」有 20 个空值（33.3%）` + `「note」里「ok」出现 45 次（占 75.0%）`，**1 次点击、3.4 s**；
- **Round 1819**：体检摘要·第一步：把「这张表哪里有问题」算出三句话并显示, feat, accepted
  - 证据：验收：`frontend/tests/health.test.mjs` **4 passed**（三句各有位置、空值不算重复、干净表不说话、长值截断仍指列）；
  - 证据：前端套件（`npm test`，在 `frontend/` 下跑） → **999/999 passed**；`check_types.sh` 与 `npm run build` 均通过；
  - 证据（待核）：二、**「重复」给的是次数最多的值 + 占比**：`ok 出现 60 次（占 60.0%）`——正常分类与异常重复由读者判断，数字给全

证据计数：可核查 4 条 / 待核 5 条
证据趋势：当前 56%，上次 25% ↑，近 30 次最高 56%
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

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `8c7d81628 fix(stats): a sampled view must say that ragged was not checked`
- `aab955a7f feat(stats): say what is wrong with the sheet, in three sentences`
- `f2638268e perf(e2e): tabs waits for the count it already checks`
- `2615e1242 perf(e2e): freeze waits for the sheet, not for a second`
- `3a81576ef perf(e2e): wait for the panel, not for the clock`
- `ff79ea691 fix(gate): one gate at a time, because two of them wait on each other's ports`
- `9a2975006 fix(gate): a hung test stage becomes a red in fifteen minutes, not an afternoon`
- `593939737 docs(progress): record that the model endpoint itself is unstable, and what that changes`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
