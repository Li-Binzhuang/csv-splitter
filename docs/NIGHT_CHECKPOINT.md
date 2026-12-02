# csvx 夜间检查点（2026-12-02 15:44）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1518**：区 IZ 分卷导出：从"只有前 10 万行"到"50 卷，每卷一键下载", feat, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **5/5**、`cargo test -p csvx-cli --test serve` **202/202**（新增 export_pages_with_start）
  - 证据：前端全套 **646/646**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 225.3s）
  - 证据（待核）：痛点：导出上限 10 万行，界面上只说了"前 100,000 行（其余 4,900,000 行未包含）"——然后呢？用户没有下一步
- **Round 1517**：区 IY 目录 gate 的唯一性排序临时文件, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli gate::` **5/5**（新增 each_gate_run_owns_a_fresh_work_dir）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 227.8s）
  - 证据（待核）：连跑 4 次完整 CLI 套件全绿（累计 14 次未再复现），`/tmp` 下 **0** 个残留 `csvx-gate-*` 目录
- **Round 1516**：区 IX 负载抖动：先修掉「输出非法 JSON」，再让失败自己说明原因, fix, partial
  - 证据：验收：`cargo test -p csvx-cli gate::` **4/4**（新增 report_slot 四条
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（含 fmt 修正
  - 证据：连跑 10 次 `cargo test -p csvx-cli --test cli` 全绿）

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 11% ↑，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JA 分卷导出的格式与编码
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `4d65fc8b feat(export): split a sheet too big for one file into volumes you can actually download`
- `8b4ee9dc docs(aoci): index the isolated gate work dir`
- `f319bc04 fix(gate): every uniqueness sort owns its own directory and proves its row count`
- `63538bcb docs(aoci): index the gate report slot`
- `75c9d93d docs: keep the round note free of bare flags`
- `d60c1627 fix(gate): never emit an empty report slot, and make the failure say why`
- `6503b6d1 docs(aoci): index the translated notices`
- `6d641d8c feat(ui): tooltips, keyboard help and error hints speak Chinese too`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
