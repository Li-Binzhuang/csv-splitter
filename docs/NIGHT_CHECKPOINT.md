# csvx 夜间检查点（2026-12-02 16:09）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1521**：区 JC 源文件编码可见 + 顺手修好「目录标签点了打不开」, feat, accepted
  - 证据：验收：`frontend/tests/sourceencoding.test.mjs` **4/4**、前端全套 **651/651**、serve **203/203**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 225.3s）
  - 证据（待核）：而服务端只接受服务目录内的**相对路径**，于是点 `orders.csv` 得到 `共 0 行`、网格空白
- **Round 1520**：区 JB GBK 源文件从"能看不能导"到"怎么导都行", fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve` **203/203**（新增 export_reads_a_gbk_sheet）
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 232.2s）
- **Round 1519**：区 JA 每一卷都能选格式与编码, feat, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **7/7**（新增编码能力与命名两组）、前端全套 **648/648**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 224.2s）

证据计数：可核查 6 条 / 待核 1 条
证据趋势：当前 14%，上次 14% →，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JD 其它入口的路径一致性走查
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `68e914b4 feat(ui): show what a file is encoded as, and make the folder tabs actually open`
- `af9c554d docs(aoci): index the export transcode`
- `9586ea41 fix(export): a GBK sheet you can read is a sheet you can export`
- `ca565cfc docs(aoci): index the volume format options`
- `490ced1f feat(export): each volume can be xlsx or GBK, and the UI stops offering impossible pairs`
- `a667ea48 docs(aoci): index the split export`
- `4d65fc8b feat(export): split a sheet too big for one file into volumes you can actually download`
- `8b4ee9dc docs(aoci): index the isolated gate work dir`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
