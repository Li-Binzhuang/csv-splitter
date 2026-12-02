# csvx 夜间检查点（2026-12-02 16:27）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1523**：区 JE 空表与坏表：从一句「共 0 行」到三种不同的话, feat, accepted
  - 证据：验收：`frontend/tests/emptysheet.test.mjs` **5/5**、`frontend/tests/errors.test.mjs` **5/5**（新增无表头一条）
  - 证据：前端全套 **659/659**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 223.6s）
  - 证据（待核）：「共 0 行」原来是四种情况说同一句话
- **Round 1522**：区 JD 路径一致性走查 → 挖出「格式转换整块英文」和 14 个单词英文按钮, fix, accepted
  - 证据：验收：`frontend/tests/ui-language.test.mjs` **3/3**（新增单词标签规则）、前端全套 **653/653**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 214.5s）
  - 证据（待核）：结果：目录标签条（上轮已修）✅、工作表预览点其他表 → `共 20,120 行` ✅
- **Round 1521**：区 JC 源文件编码可见 + 顺手修好「目录标签点了打不开」, feat, accepted
  - 证据：验收：`frontend/tests/sourceencoding.test.mjs` **4/4**、前端全套 **651/651**、serve **203/203**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 225.3s）
  - 证据（待核）：而服务端只接受服务目录内的**相对路径**，于是点 `orders.csv` 得到 `共 0 行`、网格空白

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 25% ↑，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 JF 分隔符识别与切换
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `bccc8370 docs(aoci): index the language sweep`
- `3781d1c2 fix(ui): the convert dialog and 14 stray buttons stop speaking English`
- `1cb490ae docs(aoci): index the encoding badge and path fix`
- `68e914b4 feat(ui): show what a file is encoded as, and make the folder tabs actually open`
- `af9c554d docs(aoci): index the export transcode`
- `9586ea41 fix(export): a GBK sheet you can read is a sheet you can export`
- `ca565cfc docs(aoci): index the volume format options`
- `490ced1f feat(export): each volume can be xlsx or GBK, and the UI stops offering impossible pairs`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
