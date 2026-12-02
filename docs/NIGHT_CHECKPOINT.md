# csvx 夜间检查点（2026-12-02 13:07）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1506**：走查后半段：改格的确认面板说人话 + 类型不再英文，fix, accepted
  - 证据：验收：`npm test` **629/629**、`check_notice_e2e` **4/4**、`check_filteredit_e2e` **71/71**、全量 gate **`== gate passed ==`**（26 段 202.0s）
  - 证据：**顺手发现的一个真窟窿**：`frontend/tests/cellstatus.test.mjs` **从来没进过 `npm test`**（未登记），里面的地址断言也已过期（`B3` 实为 `B4`）
  - 证据（待核）：`预览 · 还没有写入 / 1 处修改 · 共 5,000,000 行 → 5,000,000 行（行数不变） · 影响 1 行 / 写入后可用「撤销」还原 · 记录 +0 字节 · 要么全成要么不改`
- **Round 1505**：用户视角走查 big.csv + 修掉前 3 个痛点，fix, accepted
  - 证据：验收：`frontend/tests/summary.test.mjs` **4/4**、前端全套 **628/628**、`check_notice_e2e` **4/4**
  - 证据：`check_filteredit_e2e` **71/71**、全量 gate **`== gate passed ==`**（`ui-e2e ok (16.2s)`、`ui-visual ok (12.3s)`、26 段 204.5s）
  - 证据（待核）：**痛点 1（阻断）**：带筛选时点任何导出都弹「当前筛选没有任何行」，可导出菜单同时写着「前 100,000 行 / 共 625,000 行」
- **Round 1504**：区 IM 像素基线进 gate，feat, accepted
  - 证据：`scripts/check_visual_e2e.mjs --update` 重定基线，复跑 **2/2** 通过、`frozen-divider` 差异 **0.01%**
  - 证据（待核）：验收：全量 gate 新增 `ui-visual` 阶段实测 **`== ui-visual ok (12.3s) ==`**，`2/2 visual checks passed`，整轮 **`== gate passed ==`**
  - 证据（待核）：报 8.54% / 6.65% 的"回归"

证据计数：可核查 5 条 / 待核 4 条
证据趋势：当前 44%，上次 43% ↑，近 26 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IP 首屏顶部那一排图表/历史控件
- [ ] 区 IO 导出超上限说明
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `5d9c4101 fix(ui): the write confirmation reads like a sentence, not a debug dump`
- `d7bf4fae docs(aoci): index the walkthrough fixes`
- `3e6eb9f1 fix(ui): exports no longer lie about an empty filtered view, and the chrome speaks one language`
- `b7522d98 docs(aoci): index the pixel gate stage`
- `a4ccfb13 test(gate): compare pixels against a baseline the gate owns`
- `0e6c8218 docs(aoci): index the skip ledger`
- `1c1cf0b0 test(gate): a skipped stage leaves a trace`
- `c850f81b docs(aoci): index the structural timing report`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
