# csvx 夜间检查点（2026-12-18 01:36）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1943**：**E 类推一格：接线守卫从「读字符串」升级为「真过解析器」；注入 SyntaxError 必红**, test, accepted
  - 证据：一、`check_e2e_wiring.py`：对 **16 个已接线脚本**逐个跑 `node --check`；错误详情取 `SyntaxError`/`ReferenceError` 行
  - 证据：三、**成本分工写清**：完整执行仍由 `ui-e2e` 真跑（约 69 s），`node --check` 是便宜的早失败；
  - 证据：**仍是读字符串的三处**（`tests/docs.rs` 文案/<1s、`check_refusals_sync.py` 源码句、`check_doc_counts.py` 文档数字）及各自原因写进 `BUG_CLASSES` E 行
- **Round 1942**：**「偶发红」三条判据入文档 + 表变短实测：600→20 行，读者仍在第 15 行**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1941**：**门禁偶发红的第二次同形：search 夹具 /tmp 路径 pid+纳秒在并行线程可能撞名；加进程内序号，三遍全绿**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×29（最近 2026-12-18 01:36，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O41
- [ ] 区 O42
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `197ba971a docs: three criteria for a flaky gate, and the measured answer to "where does a shorter sheet land"`
- `9efe86a2f test(core): the search fixture path was a nanosecond away from colliding, so it now carries a sequence`
- `e2b7a5da1 fix(grid): a re-read only clamped the old pixel position, so a shorter sheet stopped mid-table instead of at the top`
- `22248dce1 test(search): two parallel test threads could mint the same fixture dir inside one microsecond`
- `533638b06 test(xlsx): the width-estimation number is unstable, so time it after a warm-up and keep only the upper bound`
- `659f234f9 test(bench): the /sheet probe latency is re-measured every gate, and the correction it found`
- `45d9973c7 test(e2e): a live cell draft survives the focus probe — measured, with the gap it also revealed`
- `24ee8dc2c fix(messages): the allowlist goes to zero and is deleted; the guard now rejects any English failure sentence`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
