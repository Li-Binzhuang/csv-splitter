# csvx 夜间检查点（2026-12-18 05:22）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1949**：**甲堆 #6：导出可选的「导出后校验」勾选，真跑拆→合→cmp，两行结果**, feat, accepted
  - 证据：三、`exportverify.test.mjs` **3 pass**（通过/失败/没有结果三种）；`check_exportverify_e2e.mjs` **6/6**（默认关、不勾不变、勾上真实通过）；
  - 证据：接进 `ui-e2e`；完整 gate **passed**
  - 证据：`splitblocks-e2e 14/14`，接进 ui-e2e 并在 shell 里跑 CLI `merge`+`cmp`
- **Round 1948**：**#13 归档拼回验收：真浏览器 14/14 + CLI cmp 逐字节一致；e2e 修到门禁绿**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1947**：**甲堆 #12 第一片：按块数拆分页（块数/格式/级别）；/split 写路径拒绝 + 替换动作；CLI 还原 201/201 字节一致**, feat, accepted
  - 证据：四、`check_splitblocks_e2e.mjs` 8/8（含冲突与替换），接进 `ui-e2e` 并加 CLI 回拼 `cmp` 断言；完整 gate passed
  - 证据：一、按 `UI_REACH` 的 5 条不符：**删除** Toggle Pipeline、Flow Visualization、Drag & Drop、i18n 一键切换；**Decompress 改命令行口径**
  - 证据：一、`check_e2e_wiring.py`：对 **16 个已接线脚本**逐个跑 `node --check`；错误详情取 `SyntaxError`/`ReferenceError` 行

证据计数：可核查 6 条 / 待核 0 条
证据趋势：当前 0%，上次 20% ↓，近 30 次最高 20%
跳过（最近 2 天）：ui-visual ×34（最近 2026-12-18 05:22，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `15719c128 test(ui-e2e): prove the archive merge round-trips, and close #12/#13 in the reach table`
- `6249c7046 docs(progress): Round 1851 — #12 closed with size split, measured numbers for all four steps`
- `dc787f1cb feat(split): 「按大小」 joins 「按块数」 on the page, so a size budget is reachable`
- `bae7565af feat(split): `/split` takes a byte budget, so 「每卷不超过 X MB」 has a route`
- `886890c8b docs(progress): Round 1851 records the three landed steps and the size-split remainder`
- `7f38dea84 fix(split): the unknown-format hint now names all six formats, zst included`
- `bd5c7777e docs(ui-reach): #12 now lists six formats and a changeable name; #13 carries the shared write rule`
- `580835182 feat(split): every compression format the backend takes, and an archive name you can change`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
