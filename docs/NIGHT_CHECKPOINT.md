# csvx 夜间检查点（2026-12-09 10:17）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1669**：图表板走到底：3 步出一张图, test, accepted
  - 证据：验收：真机（`walk_281.mjs` / `walk_281b.mjs`，3 行夹具）——**「插入图表…」→ 选分类列 `city` / 数值列 `amount` → 「插入图表」** = **3 次点击**
  - 证据：验收：真机（`walk_280.mjs` / `walk_280b.mjs`，3 行夹具）——**文件 → 分卷导出… → 打包成一个 ZIP 下载（1 卷）** = **3 次点击**
  - 证据：验收：前端 **906/906**（新增 `tests/gatefailures.test.mjs` 1 passed）、`typecheck=ok`；真机（`walk_279.mjs`，2 行 / 1 空值的表）
- **Round 1668**：分卷导出走到底：3 步出文件, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1667**：门禁走到底：3 步出结果；失败原因原来是不等式, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 NC 报表超时的真实长耗时
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MN 前端卷数与后端卷数的一致性守卫
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MO 大卷的实测证据
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `0532c1b2 test(ui): the parts export walked to a delivered file in three clicks`
- `b82776d6 feat(gate): the failure list reads as sentences, not inequalities`
- `3885c7be test(ui): dedupe walked to a result, not just to an enabled button`
- `7186d6fa fix(pivot): the dialog agrees with its menu entry, and reads in Chinese`
- `fa547265 feat(ui): dedupe says which row survives, and 门禁 explains what it is`
- `e359763e fix(ui): the insights panel speaks Chinese, and two drawer strings do too`
- `4076b8b9 fix(ui): the journal header speaks Chinese, not op(s)/can undo/redoable`
- `afdf0527 fix(ui): the write notice says what compare-and-set meant, in Chinese`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
