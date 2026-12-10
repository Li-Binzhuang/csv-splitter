# csvx 夜间检查点（2026-12-10 20:25）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1805**：「第二天」实测：0 次点击（标签恢复）或 1 次点击（重新打开最近）, test, accepted
  - 证据：前端 `npm test` → **995/995 passed**（`firstscreen.test.mjs` 8 条）
  - 证据（待核）：验收：真机（headless，两张表）——**刷新后标签原样恢复** `['alpha.csv','beta.csv']`、页面 3.0 s 起来；
  - 证据（待核）：[重新打开最近的文件]」**，点击后 **9 ms** 回到 `beta.csv`；
- **Round 1804**：上一轮把「换文件夹」挤掉了——补回，并把光标送进目录框, fix, accepted
  - 证据：验收：前端 `npm test` → **994/994 passed**（`firstscreen.test.mjs` 7 条）；真机实测：空态两个按钮 **`['先看一个示例', '换成我的文件夹…']`**
- **Round 1803**：首屏写明「换成我自己的表格」, feat, accepted
  - 证据：验收：前端 `npm test` → **993/993 passed**（`firstscreen.test.mjs` 6 条，新增守卫）；真机实测首屏条文案

证据计数：可核查 3 条 / 待核 2 条
证据趋势：当前 40%，上次 25% ↑，近 30 次最高 40%
跳过（最近 2 天）：ui-visual ×1（最近 2026-12-10 13:34，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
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

- `fc7182ba fix(first-run): the sample displaced the folder choice, and the panel left the caret behind`
- `1f395a93 feat(first-run): the strip also says how to bring your own table`
- `9536e1eb fix(frontend): the page calls the port it was served from, not a documented one`
- `39a21d1d test(e2e): all 27 check scripts speak line-start FAIL, and the self-test says so`
- `97960e45 ci(release): the cheapest staleness check needs no server`
- `02665123 ci(release): the artifact check opens the page, and fails if it is not the app`
- `c6e1bac7 feat(release): the tarball carries the frontend, so an installed release shows the real app`
- `4e355aa9 fix(cli): csvx | head no longer panics with a broken pipe`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
