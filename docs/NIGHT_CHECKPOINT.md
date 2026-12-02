# csvx 夜间检查点（2026-12-02 14:11）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1513**：区 IU 多列排序：能力早就有，界面在说英文；feat, accepted
  - 证据：验收：`frontend/tests/visual.test.mjs` **4/4**（新增多列往返与方向用词）、前端全套 **639/639**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（`ui-visual ok (13.0s)`
  - 证据：`gate_directory_can_require_global_uniqueness` 失败、自动重试后 `tests-retry ok (125.2s)`——已知的机器负载抖动，重试机制按设计生效）
- **Round 1512**：区 IT 当前状态看得见、也清得掉，feat, accepted
  - 证据：验收：`frontend/tests/summary.test.mjs` **5/5**（新增 orderLabel 一条）、前端全套 **638/638**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 234.7s，`ui-visual ok (13.0s)`）
  - 证据（待核）：页脚 `已筛选 625,000 行 · 已排序 amount 降序 [清除筛选][清除排序]` → 点清除排序 变 `已筛选 625,000 行`
- **Round 1511**：区 IS 列头说明改对 + 漏斗图标，fix, accepted
  - 证据：验收：`frontend/tests/a11y.test.mjs` **2/2**（新增 headerHint 两条）、前端全套 **637/637**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 217.5s，`ui-visual ok (12.8s)`）

证据计数：可核查 7 条 / 待核 1 条
证据趋势：当前 12%，上次 25% ↓，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IV 其余对话框的语言一致性
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `b9e4a518 feat(ui): the multi-key sort dialog speaks the same language as the app`
- `0590a449 docs(aoci): index the human sort label`
- `b7a3c5c9 feat(ui): say the sort in words and give it a way out`
- `b1d075db docs(aoci): index the header hint and the self-contained visual stage`
- `10ae4a6d fix(ui): a column header says what clicking it does, and the funnel stops looking like a sort arrow`
- `296b7732 docs(aoci): index the first-run guidance`
- `7a16bcb6 feat(ui): tell a first-time user three things that actually work`
- `dfac1418 docs(aoci): index the decluttered chart row`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
