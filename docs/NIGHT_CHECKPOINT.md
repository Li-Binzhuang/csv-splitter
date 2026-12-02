# csvx 夜间检查点（2026-12-02 15:58）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1520**：区 JB GBK 源文件从"能看不能导"到"怎么导都行", fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve` **203/203**（新增 export_reads_a_gbk_sheet）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 232.2s）
- **Round 1519**：区 JA 每一卷都能选格式与编码, feat, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **7/7**（新增编码能力与命名两组）、前端全套 **648/648**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 224.2s）
- **Round 1518**：区 IZ 分卷导出：从"只有前 10 万行"到"50 卷，每卷一键下载", feat, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **5/5**、`cargo test -p csvx-cli --test serve` **202/202**（新增 export_pages_with_start）
  - 证据：前端全套 **646/646**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 225.3s）
  - 证据（待核）：痛点：导出上限 10 万行，界面上只说了"前 100,000 行（其余 4,900,000 行未包含）"——然后呢？用户没有下一步

证据计数：可核查 6 条 / 待核 1 条
证据趋势：当前 14%，上次 25% ↓，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JC 界面上说明源文件编码
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `9586ea41 fix(export): a GBK sheet you can read is a sheet you can export`
- `ca565cfc docs(aoci): index the volume format options`
- `490ced1f feat(export): each volume can be xlsx or GBK, and the UI stops offering impossible pairs`
- `a667ea48 docs(aoci): index the split export`
- `4d65fc8b feat(export): split a sheet too big for one file into volumes you can actually download`
- `8b4ee9dc docs(aoci): index the isolated gate work dir`
- `f319bc04 fix(gate): every uniqueness sort owns its own directory and proves its row count`
- `63538bcb docs(aoci): index the gate report slot`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
