# csvx 夜间检查点（2026-12-04 12:43）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1612**：导出提示条说清「这份文件是哪来的字节」, feat, accepted
  - 证据：验收：`npm test` **868 passed**（新增 `tests/exportbytes.test.mjs` **6 例**）、`frontend/scripts/check_types.sh` **typecheck=ok**
- **Round 1611**：task-11：陈旧空 journal 让导出把 182.90 改成 182.9, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve` **211 passed**（新增 `an_empty_journal_does_not_change_the_exported_bytes`）；
  - 证据（待核）：实测 5,000,000 行表因此每卷少 11,927 字节
  - 证据（待核）：全量 gate **`== gate passed ==`**（26 段 **213.3s**）
- **Round 1610**：检查点生成器不再把 flag 从它的脚本路径上切下来, fix, accepted
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **0 failures**（新增 1 例：分号不得把脚本路径从子句里切走）
  - 证据：`cargo test -p csvx-cli --test docs` **25/25**、`python3 scripts/check_night_checkpoint.py` → `night_checkpoint=current` + `evidence_trend=ok`
  - 证据：一、**现象**：`docs/NIGHT_CHECKPOINT.md` 里出现了一个**没带脚本路径的 `--self-test`**（`scripts/check_night_checkpoint.py` 的那条自测），docs 守卫把它当成未实现 CLI 选项，gate 红

证据计数：可核查 5 条 / 待核 2 条
证据趋势：当前 29%，上次 12% ↑，近 30 次最高 44%
跳过：ui-visual ×2（最近 2026-12-03 20:45，CSVX_SKIP_VISUAL=1）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MK 字节来源提示只覆盖了表格导出区
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MD 巨型文件的滚动条够不到表尾
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `21092cf7 feat(export): the notice says whether the file is the source bytes or a rebuild`
- `b08d8fca fix(export): a stale empty journal no longer retypes untouched cells`
- `5f7cf56f fix(checkpoint): keep the script path when splitting evidence sentences`
- `881f5beb feat(ci): refuse to read a trend out of a rewritten history`
- `957ea8ff feat(gate): judge the evidence trend, not just the latest number`
- `c129fae1 test(serve): check every packaged volume against its window, on five million rows`
- `cc2fd280 test(scripts): ship the volume CRC checker that guards the byte-copy path`
- `6cc5bf4b docs(aoci): index the record-aware paging and the copy-path fix`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
