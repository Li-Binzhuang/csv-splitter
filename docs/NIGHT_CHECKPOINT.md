# csvx 夜间检查点（2026-12-04 10:23）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1605**：区 ME：前端 862 个用例第一次进 CI, feat, accepted
  - 证据：验收：干净副本（仓库形状 + `scripts/endpoints.json`）`npm ci` 后 `npm test` **862 passed / 0 failed**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **237.3s**，`ui-e2e ok 17.0s`、`ui-visual ok 12.7s`）
  - 证据：二、**改法**：CI 加两步——`actions/setup-node@v4`（node 20，runner 自带的 16 装不了这棵树）与 `Frontend tests`（`npm ci` + `npm test`
- **Round 1604**：区 HP：CI 里也能判「这份视觉基线还能不能用」, feat, accepted
  - 证据：验收：`frontend/scripts/check_visual_baseline.mjs` 的 `--self-test` **7/7**、前端全套 **861/861**
  - 证据：`bash scripts/check_visual_gate.sh` **2/2**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-e2e ok 16.3s`、`ui-visual ok 12.6s`）
- **Round 1603**：区 MC：逐阶段也能看出「这步没测」, feat, accepted
  - 证据：验收：`scripts/lib/gate_skips.py --self-test` **0 failures**（新增 count 断言）
  - 证据：`CSVX_SKIP_VISUAL=1 bash scripts/dev.sh gate` → **`== ui-visual skipped (0.1s) ==`** 且 exit 0、正常全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **227…
  - 证据：四、**顺手**：`scripts/lib/gate_skips.py` 的 `count` 也进了自测（6 → 7 条断言），否则这个新接口没人守

证据计数：可核查 8 条 / 待核 0 条
证据趋势：当前 0%，上次 12% ↓，近 30 次最高 44%
跳过：ui-visual ×2（最近 2026-12-03 20:45，CSVX_SKIP_VISUAL=1）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MD 巨型文件的滚动条够不到表尾
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `6e491737 feat(ci): check the committed visual baseline without a browser`
- `5e0ba6ea fix(export): refuse a pack the server cannot write, and say why in words`
- `ed66a5b9 docs(aoci): index the skip-aware gate runner`
- `4e0bba78 feat(gate): a stage that only skipped says skipped, not ok`
- `1faa528c fix(visual): a stage that could not measure reports a skip, not a pass`
- `402c7969 docs(progress): the empty-state clear is in, its browser check is next`
- `f66a9bd8 feat(ui): undo the condition from the empty state it emptied`
- `93752bea docs(progress): the skip-vs-pass round, and a one-click clear in the empty state next`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
