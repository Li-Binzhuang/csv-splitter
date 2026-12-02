# csvx 夜间检查点（2026-12-02 14:36）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1515**：区 IW 把语言守卫扩到面板、提示与库文案，feat, accepted
  - 证据：验收：`frontend/tests/ui-language.test.mjs` **2/2**、前端全套 **641/641**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 223.3s
  - 证据：`ui-e2e ok (17.8s)`、`ui-visual ok (12.8s)`
- **Round 1514**：区 IV 其余对话框的语言一致性，feat, accepted
  - 证据：验收：`frontend/tests/ui-language.test.mjs` **1/1**（新增静态守卫）、前端全套 **640/640**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 224.4s
  - 证据：**防复发**：新增静态守卫 `tests/ui-language.test.mjs`——扫 JSX 文本与 placeholder，纯英文句子（含 `ROWS（拖入）` 这类中文里夹的大写标签）
- **Round 1513**：区 IU 多列排序：能力早就有，界面在说英文；feat, accepted
  - 证据：验收：`frontend/tests/visual.test.mjs` **4/4**（新增多列往返与方向用词）、前端全套 **639/639**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（`ui-visual ok (13.0s)`
  - 证据：`gate_directory_can_require_global_uniqueness` 失败、自动重试后 `tests-retry ok (125.2s)`——已知的机器负载抖动，重试机制按设计生效）

证据计数：可核查 9 条 / 待核 0 条
证据趋势：当前 0%，上次 11% ↓，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IX 反复出现的负载抖动测试
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `61d41756 docs(aoci): index the translated dialogs`
- `6a7c79b9 feat(ui): the remaining dialogs stop speaking two languages`
- `01610bb7 docs(aoci): index the multi-key sort wording`
- `b9e4a518 feat(ui): the multi-key sort dialog speaks the same language as the app`
- `0590a449 docs(aoci): index the human sort label`
- `b7a3c5c9 feat(ui): say the sort in words and give it a way out`
- `b1d075db docs(aoci): index the header hint and the self-contained visual stage`
- `10ae4a6d fix(ui): a column header says what clicking it does, and the funnel stops looking like a sort arrow`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
