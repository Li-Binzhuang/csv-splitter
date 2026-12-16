# csvx 夜间检查点（2026-12-17 05:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1900**：**排序/筛选后选中项跟随行号实测为真（`berlin,20` → 排序后高亮 `paris,10`），已修成清空+提示**, fix, accepted
  - 证据：三、新增回归 `a_stale_journal_refuses_the_write_and_names_the_way_out`；`serve` **231 passed**（原 230 + 1）
  - 证据：二、新增 `crates/cli/tests/export_claims.rs`（**3 passed**）：①「首行固定不动」→ 60 行表断言 `state="frozen"`；
  - 证据：二、**机制（可挡住下一个实例）**：`frontend/tests/guards.test.mjs` 新增两条——①`onClick` 里出现 `refreshMeta` 就失败（只允许出错「重试」一处）；
- **Round 1899**：**刷新不再挪读者的位置：滚到第 333 行刷新后还在 333（8400→8400）**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1898**：**横幅入口核对：2 个可点、安全→危险；导出是有意引导，/journal 面板是次级入口**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×5（最近 2026-12-16 21:35，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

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

- `44efe4d8b fix(ui): a re-read keeps the reader where they were, because a refresh is not a navigation`
- `4fcdb1c9d fix(ui): a re-read only jumps to the top when the listing really reordered, so an unchanged directory keeps the reading position`
- `873be9d74 docs(exits): the banner has exactly two buttons, ordered safe before irreversible, and the rest is guidance`
- `ee5162698 fix(ui): the stale banner now says to export first, because discarding cannot be undone`
- `1140a90cd fix(serve): a stale journal now refuses the write instead of only warning about it`
- `ad5986efb docs(queue): the refusal that arrives tomorrow already has three exits, and they are all built`
- `380936329 docs(progress): the handover names the one cheap behaviour change left for tomorrow`
- `896dfab17 docs(bugs): the class page now names the mechanism for every row we closed, and only three honest gaps remain`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
