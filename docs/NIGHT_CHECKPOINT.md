# csvx 夜间检查点（2026-12-18 03:06）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1945**：**README Features 去掉 5 句假承诺：4 条删除、Decompress 改命令行口径；其余 CLI 能力补前缀**, docs, accepted
  - 证据：一、按 `UI_REACH` 的 5 条不符：**删除** Toggle Pipeline、Flow Visualization、Drag & Drop、i18n 一键切换；**Decompress 改命令行口径**
  - 证据：一、`check_e2e_wiring.py`：对 **16 个已接线脚本**逐个跑 `node --check`；错误详情取 `SyntaxError`/`ReferenceError` 行
  - 证据：三、**成本分工写清**：完整执行仍由 `ui-e2e` 真跑（约 69 s），`node --check` 是便宜的早失败；
- **Round 1944**：**产品面第一步：文档承诺 → 界面可达性普查 `docs/UI_REACH.md`，只数不改**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1943**：**E 类推一格：接线守卫从「读字符串」升级为「真过解析器」；注入 SyntaxError 必红**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×31（最近 2026-12-18 03:05，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `035091caa feat(grid): rename and drop a column from the header, both undoable through the journal`
- `1fc9966a7 fix(ui-notice): refusals keep the server's own next step; the status guess is only the fallback`
- `a15a71649 fix(ui-notice): the empty undo stack now keeps the server's own next step instead of telling the reader to refresh`
- `91e9408c5 docs(readme): five interface claims leave the feature table; every remaining row is reachable or marked command-line`
- `72f3ce5d3 docs(ui-reach): count what the docs promise against what the interface can actually reach`
- `b75e62a1e test(gate): the wiring guard now parses every wired script, and an injected SyntaxError proves it red`
- `197ba971a docs: three criteria for a flaky gate, and the measured answer to "where does a shorter sheet land"`
- `9efe86a2f test(core): the search fixture path was a nanosecond away from colliding, so it now carries a sequence`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
