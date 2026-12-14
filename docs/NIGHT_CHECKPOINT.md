# csvx 夜间检查点（2026-12-14 11:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1833**：**回车暂存现在会吭声**——12-11 记下的缺陷已修, fix, accepted
  - 证据：⌘+回车后 → **`已写入 1 格：amount → 1234——点「撤销修改」可以恢复刚才改过的单元格`**；`sheetstate.test.mjs` **7 passed**；前端套件 **1028/1028**
  - 证据：** `frontend/tests/lookupreport.test.mjs` **4 条**：三数字解析（含「别的写法不许半匹配成假数字」）、三种状态句（全中 / 有缺 / 没有数字时回到旧句）、子句落在实际列名（原名 / `_ref` / 空列名跳过 / 什么都没有返回 `null`）
  - 证据：**验收**：`node --test frontend/tests/lookupreport.test.mjs` → **4/4 pass**；在 `frontend/` 里跑 `npm test` → **1018/1018 pass**（由 1014 + 4）
- **Round 1832**：**纠正上一轮的一条错误结论**：后端解析条件时也会 trim，所以「裁空白会筛到另一组」是错的, fix, accepted
  - 证据：③点不了的句子**渲染成文字**（`health-line`），不再是点了没反应的按钮；`health.test.mjs` **15 passed**、前端 **1026/1026**
  - 证据（待核）：验收：同一张表上比对了三种子句（实测 `/rows` 返回的行号）：`city= paris` → **ids [3,7,11,15,19,23,27]**（7 行）
  - 证据（待核）：`city=paris` → **同一批 ids**、`city=" paris"`（引号）→ **0 行**；即**只差空格的那一组根本筛不出来**
- **Round 1831**：体检补上第三类脏：**「同一个值几种写法」，顺手修掉一个会筛错行的 bug**, feat, accepted
  - 证据：点这句 → 网格 **28 → 9 行**（` paris` 那一组）；`frontend/tests/variants.test.mjs` **4 passed**；`health.test.mjs` **14 passed**；前端套件 **1024/1024**
  - 证据（待核）：验收：真机（脏表）体检现在 **4 句**，其中 **`「city」有 3 种写法其实是同一个值（前后空格 / 全角，共 23 行）`**；

证据计数：可核查 5 条 / 待核 3 条
证据趋势：当前 38%，上次 57% ↓，近 30 次最高 78%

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

- `238e9edb1 docs(day): follow the document as a stranger would, and fix the two places it lied`
- `9d518faa5 docs(day): one table for the whole day, with the conclusion up front`
- `78da8abfb docs(day): verify the two last steps the way they were asked for — filtered export and reopen`
- `5d3ec394d fix(sheet): staging an edit now says so, instead of leaving the notice empty`
- `39c2ace97 docs(progress): replace the stale handover with what is actually next`
- `9453ec749 docs(day): finish the walkthrough — edit, clear filter, export xlsx, reopen`
- `aa224a787 docs(day): first five steps of a whole working day, timed in one continuous run`
- `7866d2ec1 fix(stats): correct yesterday's claim — the backend trims too, so that group cannot be filtered at all`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
