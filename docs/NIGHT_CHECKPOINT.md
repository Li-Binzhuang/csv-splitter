# csvx 夜间检查点（2026-12-15 12:34）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1846**：**批量写到一半失败：不留半成品、不删成品、逐条说清哪几张成了**, fix, accepted
  - 证据：三、`cargo test -p csvx-core --lib` **937 passed**（含 read/write 措辞 3 条 + 无残留 1 条），`cargo test -p csvx-cli --test serve` **225 passed**，fmt/clippy 干净
  - 证据：三、`frontend/tests/firstrun.test.mjs` / `firstscreen.test.mjs` 两处守卫同步更新（第一步 id 与 shell 可达性），前端 **1062/1062**
  - 证据：一、`batchconvert.test.mjs` **12 passed**（每次运行一个名字、同秒不重复、停止句无 markdown），前端 **1062/1062**
- **Round 1845**：**首屏就能撞见「目录体检」：全新用户 3 秒看见入口、4 秒进到排序**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1844**：**O46 / O49 两条判断项拍板 + O46 顺带修掉「连跑两次撞名」**, fix, accepted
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

- `2f72056a9 docs(findability): whether a new reader learns about folder-wide checking within thirty seconds`
- `353a4ae86 feat(first-run): the folder check is now the first thing a new reader sees`
- `72c9c185b fix(convert): one directory per run, and the two open judgements decided`
- `c1b850316 fix(convert): stop actually stops, and the sheets already converted say they can be kept`
- `df5405165 fix(health): exactly one rescan button in the folder dialog`
- `054465fa5 fix(health): an empty folder now says it is empty instead of looking like a dead button`
- `a223c93ec docs(day): one page of what a user gained today, and a handover for tomorrow`
- `3138c7dfb feat(history): name the cells, handle length, and let the rewind itself be undone`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
