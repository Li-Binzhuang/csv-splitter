# csvx 夜间检查点（2026-12-15 10:26）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1841**：**O47：空目录点「开始看」不再一声不吭**, fix, accepted
  - 证据：一、判据收在 `healthLayout` 里，不散在组件里（`frontend/tests/folderhealth.test.mjs` **11 passed**）
  - 证据：一、**`frontend/tests/editlog.test.mjs` 7 passed**（新增列字母 A/Z/AA、地址清单、超 6 处收尾），前端套件 **1054/1054**
  - 证据：一、**`frontend/tests/editlog.test.mjs` 4 passed**（新条目在上、规模按格/行读、退回影响、三种历史长度说法），前端套件 **1051/1051**
- **Round 1840**：**编辑历史补齐三件：点名格子、三种长度、退回可撤销**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1839**：**编辑历史：改 10 格 → 看 10 条 → 退回第 6 条之前（先报影响 5 步/5 格）**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 78%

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

- `a223c93ec docs(day): one page of what a user gained today, and a handover for tomorrow`
- `3138c7dfb feat(history): name the cells, handle length, and let the rewind itself be undone`
- `4c40388f4 feat(history): see the ten cells you changed, and rewind to before the sixth`
- `c1b8c1005 fix(serve): closing the terminal window now stops the service, and a second launch reuses the running one`
- `efe2fd88a feat(release): a double-clickable launcher, so starting it is not a terminal lesson`
- `ca770b41d docs(findability): where today's new abilities live, and the one that lives in the terminal`
- `14741935a ci(gate): the first unified run of today's twenty-three commits, and what it caught`
- `3ce534095 chore(fmt): land the rustfmt and checkpoint text already on disk, so round start is a clean tree`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
