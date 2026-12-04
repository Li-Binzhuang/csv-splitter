# csvx 夜间检查点（2026-12-04 10:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1608**：区 HS：证据在变薄，gate 现在看得见, feat, accepted
  - 证据：验收：`python3 scripts/lib/evidence.py --self-test` **9 条 0 失败**
  - 证据：`python3 scripts/check_night_checkpoint.py` 输出
  - 证据：`evidence_trend=drifting mean_share=16.7% rounds=5 …` 且 exit 0
- **Round 1607**：区 MG：5,000,000 行上逐卷对 sha，0 处不一致, accepted
  - 证据：window1 与源文件前 100,001 行 sha 一致（`23cf0b4d0f45…`，4,906,413 字节）
  - 证据（待核）：一、**为什么还要单独跑**：上一轮只在小样（3 行）与 3,000,000 行文件上验过「窗口=源」与「part1=窗口」，但**整包 50 卷逐一比对**没做过
  - 证据（待核）：这次把整条链路走完：50 次窗口取数（**35.4s**）→ 一次打包（**9.1s**、69.5 MB）→ 解包 → 逐卷 sha256
- **Round 1606**：数据损坏修复：182.90 不再变成 182.9, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve` **210 passed**（新增 2 条）、`cargo test -p csvx-core record_tests` **5 passed**
  - 证据：三、**先写会红的用例**：`an_archive_volume_matches_the_window_copy` 第一版断言写成「窗口=表头+1 行」，实际 limit=2 是 2 行——**是我的预期错**
  - 证据（待核）：一、**S2（重排版）**：字节拷贝路径的判据是 `limit < sql::DEFAULT_LIMIT(=1000)`，标准卷 100,000 行永远不满足 → 永远走 DuckDB

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 33% →，近 30 次最高 44%
跳过：ui-visual ×2（最近 2026-12-03 20:45，CSVX_SKIP_VISUAL=1）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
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

- `c129fae1 test(serve): check every packaged volume against its window, on five million rows`
- `cc2fd280 test(scripts): ship the volume CRC checker that guards the byte-copy path`
- `6cc5bf4b docs(aoci): index the record-aware paging and the copy-path fix`
- `f7280169 docs(progress): record the corruption fix and the next first step`
- `575ba576 fix(serve): a 100k-row volume is a byte copy again, and archive volumes split by record`
- `a96bdc77 fix(core): page CSV by record, not by physical line`
- `b1721561 docs(aoci): index the CI frontend stage and the baseline checker`
- `003089c5 feat(ci): run the frontend suite on every push`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
