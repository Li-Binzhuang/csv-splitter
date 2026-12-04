# csvx 夜间检查点（2026-12-04 10:53）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1610**：检查点生成器不再把 flag 从它的脚本路径上切下来, fix, accepted
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **0 failures**（新增 1 例：分号不得把脚本路径从子句里切走）
  - 证据：`cargo test -p csvx-cli --test docs` **25/25**、`python3 scripts/check_night_checkpoint.py` → `night_checkpoint=current` + `evidence_trend=ok`
  - 证据：一、**现象**：`docs/NIGHT_CHECKPOINT.md` 里出现了一个**没带脚本路径的 `--self-test`**（`scripts/check_night_checkpoint.py` 的那条自测），docs 守卫把它当成未实现 CLI 选项，gate 红
- **Round 1609**：区 HS 证据历史进 CI，feat 交付
  - 证据：实测：`evidence.py --self-test` → `evidence_self_test_failures=0`（新增 5 例：升序干净 / 倒序 / 重复轮次 /（脚本：`scripts/lib/evidence.py`）
  - 证据：`evidence_trend=ok mean_share=18.3% rounds=5`，**rc=0**（真实历史 30 行 0 问题，不误报）；
  - 证据：`check_night_checkpoint.py --self-test` → **0 failures**；CI 步骤的内联脚本本地原样跑过（脚本：`scripts/lib/evidence.py`）
- **Round 1608**：区 HS：证据在变薄，gate 现在看得见, feat, accepted
  - 证据：验收：`python3 scripts/lib/evidence.py --self-test` **9 条 0 失败**；`python3 scripts/check_night_checkpoint.py` 输出
  - 证据：`evidence_trend=drifting mean_share=16.7% rounds=5 …` 且 exit 0
  - 证据：二、**改法**：`scripts/lib/evidence.py` 给出判词（取最近 5 轮均值）

证据计数：可核查 9 条 / 待核 0 条
证据趋势：当前 0%，上次 22% ↓，近 30 次最高 44%
跳过：ui-visual ×2（最近 2026-12-03 20:45，CSVX_SKIP_VISUAL=1）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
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

- `bd50bdab fix(checkpoint): keep the script path when splitting evidence sentences`
- `881f5beb feat(ci): refuse to read a trend out of a rewritten history`
- `957ea8ff feat(gate): judge the evidence trend, not just the latest number`
- `c129fae1 test(serve): check every packaged volume against its window, on five million rows`
- `cc2fd280 test(scripts): ship the volume CRC checker that guards the byte-copy path`
- `6cc5bf4b docs(aoci): index the record-aware paging and the copy-path fix`
- `f7280169 docs(progress): record the corruption fix and the next first step`
- `575ba576 fix(serve): a 100k-row volume is a byte copy again, and archive volumes split by record`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
