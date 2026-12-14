# csvx 夜间检查点（2026-12-14 20:34）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1840**：**编辑历史补齐三件：点名格子、三种长度、退回可撤销**, feat, accepted
  - 证据：一、**`frontend/tests/editlog.test.mjs` 7 passed**（新增列字母 A/Z/AA、地址清单、超 6 处收尾），前端套件 **1054/1054**
  - 证据：一、**`frontend/tests/editlog.test.mjs` 4 passed**（新条目在上、规模按格/行读、退回影响、三种历史长度说法），前端套件 **1051/1051**
  - 证据：三、守卫：`crates/cli/tests/serve.rs` 的 `closing_the_terminal_stops_the_server` 断言源码里 SIGINT/SIGTERM/SIGHUP 三处都指向同一个 handler
- **Round 1839**：**编辑历史：改 10 格 → 看 10 条 → 退回第 6 条之前（先报影响 5 步/5 格）**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1838**：**双击启动的出口：关窗口真的会停服务**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 78%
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

- `4c40388f4 feat(history): see the ten cells you changed, and rewind to before the sixth`
- `c1b8c1005 fix(serve): closing the terminal window now stops the service, and a second launch reuses the running one`
- `efe2fd88a feat(release): a double-clickable launcher, so starting it is not a terminal lesson`
- `ca770b41d docs(findability): where today's new abilities live, and the one that lives in the terminal`
- `14741935a ci(gate): the first unified run of today's twenty-three commits, and what it caught`
- `3ce534095 chore(fmt): land the rustfmt and checkpoint text already on disk, so round start is a clean tree`
- `6f02bcb2f ci(release): the shipped binary has to prove its version, and serve now runs in a clean HOME`
- `1aad30480 fix(release): refuse to package a stale binary, after a clean-home run exposed why it matters`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
