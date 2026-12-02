# csvx 夜间检查点（2026-12-02 14:02）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1512**：区 IT 当前状态看得见、也清得掉，feat, accepted
  - 证据：验收：`frontend/tests/summary.test.mjs` **5/5**（新增 orderLabel 一条）、前端全套 **638/638**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 234.7s，`ui-visual ok (13.0s)`）
  - 证据（待核）：页脚 `已筛选 625,000 行 · 已排序 amount 降序 [清除筛选][清除排序]` → 点清除排序 变 `已筛选 625,000 行`
- **Round 1511**：区 IS 列头说明改对 + 漏斗图标，fix, accepted
  - 证据：验收：`frontend/tests/a11y.test.mjs` **2/2**（新增 headerHint 两条）、前端全套 **637/637**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 217.5s，`ui-visual ok (12.8s)`）
- **Round 1510**：区 IR 首次使用引导，feat, accepted
  - 证据：验收：`frontend/tests/firstrun.test.mjs` **4/4**、前端全套 **637/637**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 209.8s）
  - 证据（待核）：`先导一小段看看`（导出前 1,000 行核对格式）＋`不用了`

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 12% ↑，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IU 多列排序的可视化
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `b1d075db docs(aoci): index the header hint and the self-contained visual stage`
- `10ae4a6d fix(ui): a column header says what clicking it does, and the funnel stops looking like a sort arrow`
- `296b7732 docs(aoci): index the first-run guidance`
- `7a16bcb6 feat(ui): tell a first-time user three things that actually work`
- `dfac1418 docs(aoci): index the decluttered chart row`
- `891a6236 feat(ui): the chart row stops showing buttons that cannot be pressed`
- `6705f80f docs(aoci): index the honest export wording`
- `67357e02 fix(export): say how many rows did not make it, and stop saving orders.csv.csv`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
