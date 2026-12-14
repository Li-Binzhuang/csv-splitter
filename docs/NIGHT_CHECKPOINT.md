# csvx 夜间检查点（2026-12-14 20:03）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1838**：**双击启动的出口：关窗口真的会停服务**, fix, accepted
  - 证据：三、守卫：`crates/cli/tests/serve.rs` 的 `closing_the_terminal_stops_the_server` 断言源码里 SIGINT/SIGTERM/SIGHUP 三处都指向同一个 handler
  - 证据：`cargo test -p csvx-cli --test serve` **224 passed**（含新增 1 条）
  - 证据：① `cargo fmt --check` **红**（12 处 diff，全在 `serve.rs` 的 `mkdir` 分支）→ `cargo fmt` 后复跑 **绿（2 s）**；
- **Round 1837**：**统一门禁全绿：fmt / clippy / test / release-check / gate 五项过**, ci, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1836**：**交给没装 Rust 的人：干净 HOME 里跑通，并修掉「发旧二进制」**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 17% ↓，近 30 次最高 78%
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

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `efe2fd88a feat(release): a double-clickable launcher, so starting it is not a terminal lesson`
- `ca770b41d docs(findability): where today's new abilities live, and the one that lives in the terminal`
- `14741935a ci(gate): the first unified run of today's twenty-three commits, and what it caught`
- `3ce534095 chore(fmt): land the rustfmt and checkpoint text already on disk, so round start is a clean tree`
- `6f02bcb2f ci(release): the shipped binary has to prove its version, and serve now runs in a clean HOME`
- `1aad30480 fix(release): refuse to package a stale binary, after a clean-home run exposed why it matters`
- `e19156e04 ci(batch): a script that proves batch conversion leaves the originals alone`
- `1902a59ff feat(convert): batch a whole folder into utf-8 in two clicks, never touching the originals`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
