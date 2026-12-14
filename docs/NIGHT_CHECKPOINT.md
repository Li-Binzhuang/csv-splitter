# csvx 夜间检查点（2026-12-14 18:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1837**：**统一门禁全绿：fmt / clippy / test / release-check / gate 五项过**, ci, accepted
  - 证据：① `cargo fmt --check` **红**（12 处 diff，全在 `serve.rs` 的 `mkdir` 分支）→ `cargo fmt` 后复跑 **绿（2 s）**；
  - 证据：③ `cargo test -p csvx-cli` **绿 109 s**（10 / 556 / 6 / 25 / 224 / 2 全 ok）、`cargo test -p csvx-core` **绿 10 s**；
  - 证据：④ `scripts/release-check.sh` **绿 82 s**（含 `version matches Cargo.toml (4.2.0)`、`/rows answered with keys`）；
- **Round 1836**：**交给没装 Rust 的人：干净 HOME 里跑通，并修掉「发旧二进制」**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1835**：**批量转换：20 张混合编码 → 新目录，2 次点击 / 2.0 s，原文件字节未变**, feat, accepted
  - 证据：验收：夹具 `/tmp/mix` = 10 UTF-8 + 6 GBK + 2 UTF-16LE + 2 列数不齐（`frontend/tests/batchconvert.test.mjs` 覆盖同一套目标路径规则）；顶部「目录体检」（打开即扫）→「全部转成 UTF-8（20 张）」
  - 证据：三、`batchconvert.test.mjs` **6 passed**（目标/重名/目录名/失败翻译/汇总/看不了的原因），前端 **1044/1044**，`cargo check` 通过
  - 证据（待核）：**2 次点击 / 2 016 ms**，`20 张全部转好了 · 新目录 utf8-20261214-163422/（原文件不动）`，失败 0；

证据计数：可核查 5 条 / 待核 1 条
证据趋势：当前 17%，上次 25% ↓，近 30 次最高 78%
跳过（最近 2 天）：workflow ×1（最近 2026-12-14 18:31，Chrome did not start）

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

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `3ce534095 chore(fmt): land the rustfmt and checkpoint text already on disk, so round start is a clean tree`
- `6f02bcb2f ci(release): the shipped binary has to prove its version, and serve now runs in a clean HOME`
- `1aad30480 fix(release): refuse to package a stale binary, after a clean-home run exposed why it matters`
- `e19156e04 ci(batch): a script that proves batch conversion leaves the originals alone`
- `1902a59ff feat(convert): batch a whole folder into utf-8 in two clicks, never touching the originals`
- `98668e0dc fix(health): the batch result names the directory the files actually went into, and stops showing markdown asterisks`
- `bf2cf514d feat(health): batch encoding conversion lives inside the folder check, and tables it cannot read stop disappearing`
- `43316cdc2 docs(health): close the batch-health arc with one evidence block`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
