# csvx 夜间检查点（2026-12-14 18:28）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1836**：**交给没装 Rust 的人：干净 HOME 里跑通，并修掉「发旧二进制」**, fix, accepted
  - 证据：验收：`dist/csvx-4.2.0-darwin-arm64.tar.gz`（由 `scripts/package_release.sh` 打出，含 `web/` 5 项资产）解包到临时 HOME（`/tmp/cleanhome`，空配置）
  - 证据：自动打开 `orders.csv`、**首行渲染 `1 O0001 C0002 10 ok`**（28 行视口、`scripts/release-check.sh` 的 6 项均 `ok`）、`/assets/*.js|css` 均 200
- **Round 1835**：**批量转换：20 张混合编码 → 新目录，2 次点击 / 2.0 s，原文件字节未变**, feat, accepted
  - 证据：验收：夹具 `/tmp/mix` = 10 UTF-8 + 6 GBK + 2 UTF-16LE + 2 列数不齐（`frontend/tests/batchconvert.test.mjs` 覆盖同一套目标路径规则）；顶部「目录体检」（打开即扫）→「全部转成 UTF-8（20 张）」
  - 证据：三、`batchconvert.test.mjs` **6 passed**（目标/重名/目录名/失败翻译/汇总/看不了的原因），前端 **1044/1044**，`cargo check` 通过
  - 证据（待核）：**2 次点击 / 2 016 ms**，`20 张全部转好了 · 新目录 utf8-20261214-163422/（原文件不动）`，失败 0；
- **Round 1834**：**反向夹具复验 + 口径变更第 3 条：分类列的重复不算问题**, fix, accepted
  - 证据：验收：另建一份「反着来」的夹具（`frontend/tests/folderhealth.test.mjs` 的排序规则同样被反向数据验证）——17 张干净表叫 `aaa-clean-*`（字母序最前、60–380 行），3 张坏表叫 `zz-*`（字母序最末、仅 40 行）
  - 证据：三、`health.test.mjs` **18 passed**（新增「分类列不报 / 重复主键要报」），前端 **1037/1037**
  - 证据（待核）：结果：**2 次点击 / 916 ms**，`20 张表，3 张要先处理，17 张没问题；先看：zz-numbertext.csv、zz-empty.csv、zz-ragged.csv`

证据计数：可核查 6 条 / 待核 2 条
证据趋势：当前 25%，上次 67% ↓，近 30 次最高 78%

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

- `6f02bcb2f ci(release): the shipped binary has to prove its version, and serve now runs in a clean HOME`
- `1aad30480 fix(release): refuse to package a stale binary, after a clean-home run exposed why it matters`
- `e19156e04 ci(batch): a script that proves batch conversion leaves the originals alone`
- `1902a59ff feat(convert): batch a whole folder into utf-8 in two clicks, never touching the originals`
- `98668e0dc fix(health): the batch result names the directory the files actually went into, and stops showing markdown asterisks`
- `bf2cf514d feat(health): batch encoding conversion lives inside the folder check, and tables it cannot read stop disappearing`
- `43316cdc2 docs(health): close the batch-health arc with one evidence block`
- `b909d3bcc fix(health): repetition belongs to columns that should be unique, and the ranking survives a reversed fixture`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
