# csvx 夜间检查点（2026-12-14 14:26）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1833**：**回车暂存现在会吭声**——12-11 记下的缺陷已修, fix, accepted
  - 证据：⌘+回车后 → **`已写入 1 格：amount → 1234——点「撤销修改」可以恢复刚才改过的单元格`**；`sheetstate.test.mjs` **7 passed**；前端套件 **1028/1028**
  - 证据：** `frontend/tests/lookupreport.test.mjs` **4 条**：三数字解析（含「别的写法不许半匹配成假数字」）、三种状态句（全中 / 有缺 / 没有数字时回到旧句）、子句落在实际列名（原名 / `_ref` / 空列名跳过 / 什么都没有返回 `null`）
  - 证据：**验收**：`node --test frontend/tests/lookupreport.test.mjs` → **4/4 pass**；在 `frontend/` 里跑 `npm test` → **1018/1018 pass**（由 1014 + 4）
- **Round 1832**：目录级体检：**20 张表 864 ms 看完并排好序**, feat, accepted
  - 证据：`frontend/tests/folderhealth.test.mjs` **5 passed**（排序含同分按行数再按路径）；前端套件 **1034/1034**
  - 证据（待核）：**864 ms** 出表：`20 张表，12 张要先处理；先看：sheet-00.csv、sheet-12.csv、sheet-04.csv`
- **Round 1832**：**纠正上一轮的一条错误结论**：后端解析条件时也会 trim，所以「裁空白会筛到另一组」是错的, fix, accepted
  - 证据：`frontend/tests/folderhealth.test.mjs` **5 passed**（排序含同分按行数再按路径）；前端套件 **1034/1034**
  - 证据（待核）：**864 ms** 出表：`20 张表，12 张要先处理；先看：sheet-00.csv、sheet-12.csv、sheet-04.csv`

证据计数：可核查 5 条 / 待核 2 条
证据趋势：当前 29%，上次 57% ↓，近 30 次最高 78%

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

- `76d40bbfd docs(recovery): an external change to the cell being edited is refused, not overwritten`
- `747c3ce77 fix(export): retry was real all along, so say what it actually does`
- `9f31f55c2 docs(recovery): an export failure explains itself; whether retry re-runs is still open`
- `7c116a3e2 test(danger): an undoable claim now has to point at evidence`
- `bf9a62692 docs(recovery): the delete promise holds — 30 rows, 29, back to 30 with the values`
- `94eecb4b8 docs(recovery): undo and redo round-trip measured; the delete promise is only a promise`
- `136903693 ci(docs): two writing rules for instructions someone will follow, checked by a script`
- `238e9edb1 docs(day): follow the document as a stranger would, and fix the two places it lied`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
