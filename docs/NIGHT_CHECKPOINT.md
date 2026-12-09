# csvx 夜间检查点（2026-12-09 15:37）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1726**：`区 MZ` 收尾：作业失败可重试；并纠正路线图里「作业面板」这个不存在的表面, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1725**：docs 守卫第 6 次；这次不再靠记性：本地 pre-commit 跑**真的那条测试**, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` → **25 passed**；新增 `scripts/install_git_hooks.sh`（`sh -n` 通过、执行后装上 `.git/hooks/pre-commit`）；
  - 证据（待核）：一、**第 6 次同类**：Round 1721 把「更新模式」写成**独占一行的裸选项名**，没有 `scripts/` 路径绑在一行——CI 抓到、本地 gate 没抓到（因为那句是在 gate 之后写的）
  - 证据（待核）：二、**为什么这次不同**：Round 1710 我试过写「判据的副本」，结果**副本与原判据不一致**（多报 4 个），已删；
- **Round 1724**：前端自己抛的英文哨兵也进翻译表：`canvas unavailable`, fix, accepted
  - 证据：验收：前端 `npm test` → **934/934 passed**（`errors.test.mjs` 13 条，新增「a canvas-less browser is described, not named」

证据计数：可核查 2 条 / 待核 2 条
证据趋势：当前 50%，上次 40% ↑，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×8（最近 2026-12-09 15:18，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `a5bcb50f docs: round 1725 — the guard is installed where it costs seconds, not a CI round trip`
- `75667c17 fix(docs): bind the baseline-update record to its script, and hook the guard locally`
- `64aae905 docs: round 1724 — sentinels we throw ourselves now reach the translator`
- `4969eb11 fix(errors): our own thrown sentinels go through the known-message table`
- `4207f53d docs: round 1723 — a guard for English left in Chinese dialog copy`
- `41cb05bb fix(i18n): translate the catalog hint, and guard dialog copy against English`
- `e0854c5b docs: round 1722 — the formula picker is drop-down only, and now Chinese only`
- `8b5bf56f fix(i18n): the insert-formula dialog speaks one language`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
