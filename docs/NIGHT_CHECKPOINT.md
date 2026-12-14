# csvx 夜间检查点（2026-12-14 16:34）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1835**：**批量转换：20 张混合编码 → 新目录，2 次点击 / 2.0 s，原文件字节未变**, feat, accepted
  - 证据：三、`batchconvert.test.mjs` **6 passed**（目标/重名/目录名/失败翻译/汇总/看不了的原因），前端 **1044/1044**，`cargo check` 通过
  - 证据（待核）：验收：夹具 `/tmp/mix` = 10 UTF-8 + 6 GBK + 2 UTF-16LE + 2 列数不齐；顶部「目录体检」（打开即扫）→「全部转成 UTF-8（20 张）」
  - 证据（待核）：**2 次点击 / 2 016 ms**，`20 张全部转好了 · 新目录 utf8-20261214-163422/（原文件不动）`，失败 0；
- **Round 1834**：**反向夹具复验 + 口径变更第 3 条：分类列的重复不算问题**, fix, accepted
  - 证据：三、`health.test.mjs` **18 passed**（新增「分类列不报 / 重复主键要报」），前端 **1037/1037**
  - 证据（待核）：验收：另建一份「反着来」的夹具——17 张干净表叫 `aaa-clean-*`（字母序最前、60–380 行），3 张坏表叫 `zz-*`（字母序最末、仅 40 行）
  - 证据（待核）：结果：**2 次点击 / 916 ms**，`20 张表，3 张要先处理，17 张没问题；先看：zz-numbertext.csv、zz-empty.csv、zz-ragged.csv`
- **Round 1833**：**回车暂存现在会吭声**——12-11 记下的缺陷已修, fix, accepted
  - 证据：三、两处都有边界测试（95% 放过、83% 照报；50% 升档、10% 不升），`health.test.mjs` **17 passed**、前端 **1036/1036**
  - 证据（待核）：**2 次点击 / 914 ms**，排在最前的三张正好是那三张坏表，17 张干净表零误报
  - 证据（待核）：一、**整列同一个值（≥95%）不再算「重复」**：状态位/导出标记/单一地区都这样；不改则干净桶永远空（实测 17/17 误报）

证据计数：可核查 3 条 / 待核 6 条
证据趋势：当前 67%，上次 67% →，近 30 次最高 78%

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

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `98668e0dc fix(health): the batch result names the directory the files actually went into, and stops showing markdown asterisks`
- `bf2cf514d feat(health): batch encoding conversion lives inside the folder check, and tables it cannot read stop disappearing`
- `43316cdc2 docs(health): close the batch-health arc with one evidence block`
- `b909d3bcc fix(health): repetition belongs to columns that should be unique, and the ranking survives a reversed fixture`
- `d6cecd63b fix(health): a constant column is structure, and a half-empty column is serious`
- `1dee10702 feat(health): rows appear while the folder is still being scanned, and the big-file cost is measured`
- `1177506ce feat(health): batch health for a whole folder, ranked so the first three are obvious`
- `76d40bbfd docs(recovery): an external change to the cell being edited is refused, not overwritten`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
