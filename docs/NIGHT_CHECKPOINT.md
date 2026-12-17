# csvx 夜间检查点（2026-12-17 23:38）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1939**：**C 类：实测值有了一条命令 + 自动比对；复核还纠正了一处文档断言（「与表大小无关」漏了前提）**, test, accepted
  - 证据：二、`scripts/check_probe_latency.py`（gate 阶段 `probe-latency`）：自起 serve，量 3 行 / 200k 无索引 / 200k 建 `.idx` 后三档；
  - 证据：四、`BUG_CLASSES` 的 C 从「只能靠人复查」改为分档结论；**完整 gate passed**（`probe_latency=ok ...`）
  - 证据：四、**完整 gate passed**（含 `draft-focus-e2e=ok 12/12`）
- **Round 1938**：**交给前体检：零清单守卫仍绿；A4 有了真机制（`check_draftfocus_e2e.mjs` 12 条），并实测出一个新缺口**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1937**：**先查消费方再清：8 条全改中文，债务归零，删掉允许清单，守卫改成「任何英文都红」**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×25（最近 2026-12-17 23:37，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `45d9973c7 test(e2e): a live cell draft survives the focus probe — measured, with the gap it also revealed`
- `24ee8dc2c fix(messages): the allowlist goes to zero and is deleted; the guard now rejects any English failure sentence`
- `040f787d0 docs(progress): round 1848 — the empty undo stack is pinned, and the two dead mappings are not dead`
- `022af3fa3 test(serve): an empty undo/redo stack says the state and the next step`
- `e6e5d78bf fix(serve): the last eight English failure sentences speak Chinese, and the allowlist is deleted`
- `7a311f904 fix(serve): sql, search, replace and formula-missing messages speak Chinese; the debt list halves to eight`
- `be02f8eb4 fix(serve): four parameter-missing messages speak Chinese, and the debt list drops from sixteen to twelve`
- `07eadde5d test(counts): every repeated number names one source, and three stale copies fail the gate`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
