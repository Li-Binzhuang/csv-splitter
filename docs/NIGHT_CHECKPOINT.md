# csvx 夜间检查点（2026-12-07 12:24）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1617**：打包进度说出「几卷」，以及冷启动 64 小时的判断, feat, accepted
  - 证据：验收：前端 `tests/zipdownload.test.mjs` **11 passed**（新增 `the packing line names how many volumes it is writing`）；全套 **876/876**；`typecheck=ok`
  - 证据（待核）：一、**用户可见**：状态栏原来说「正在打包…45%（272 KB / 1.4 MB）」，看不出要等几个文件
  - 证据（待核）：「正在打包 **25 卷**…45%（…）」「已打包 25 卷（69.5 MB）」；调用方不给卷数时保持旧文案（不硬塞「0 卷」）
- **Round 1616**：真浏览器点一遍新功能 + 卷大小记住上次选择, feat, accepted
  - 证据：验收：探针 `walk_217.mjs`（真 Chrome + 真 serve，5,000,000 行 `big.csv`）
  - 证据：验收（第二项）：`frontend/tests/exportlimit.test.mjs` **4 passed**；浏览器探针 `walk_217b.mjs`：默认 100000 → 选 500000 → 按钮变「（10 卷）」→ **刷新后仍 500000**、按钮仍「（10 卷）」
  - 证据（待核）：选 100k → 提示「需要 **50** 卷」、按钮「（50 卷）」；切 200k → 提示「需要 **25** 卷（每卷最多 200,000 行，共 5,000,000 行）」、按钮「（25 卷）」；
- **Round 1615**：重编自证 parts=49 快速拒绝 + 拒绝文案不再瞎猜, fix, accepted
  - 证据：测试：`tests/filteredexport.test.mjs` **5 passed**（新增 `a refusal says what the server said, not what the status usually means`）
  - 证据：三、**浏览器复核**（探针 `walk_216.mjs`）：分卷对话框显示「这张表需要 50 卷（每卷最多 100,000 行，共 5,000,000 行），每次下载一卷」，ZIP 按钮「打包成一个 ZIP 下载（50 卷）」；
  - 证据（待核）：验收：`cargo build -p csvx-cli` 后二进制 **Dec 4 16:24:16**（晚于 `e07c4a40` 的 14:30:33）；活服务实测（探针 `curl -w 'http=%{http_code} t=%{time_total}'`，5,000,000 行 `big.csv`）

证据计数：可核查 5 条 / 待核 4 条
证据趋势：当前 44%，上次 33% ↑，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 MQ 压缩滚动的「比例」与实际是否一致
- [ ] 区 MN 前端卷数与后端卷数的一致性守卫
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MO 大卷的实测证据
- [ ] 区 MP 字节提示的端到端文案
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `93beadaf docs(progress): name the directory instead of the npm flag the docs guard rejects`
- `0cd8a6f7 feat(report): generated reports and chart PNGs never claim to be source bytes`
- `51839be2 feat(export): the packing line says how many volumes it is writing`
- `7e2a416e feat(export): a volume and the column dialog say which bytes they hand over`
- `33b1e835 feat(export): remember the volume size, and prove the selector drives the request`
- `7a038311 feat(export): remember the volume size you picked last time`
- `c934e374 feat(export): pick how many rows a volume holds (100k / 200k / 500k)`
- `e097803c docs(progress): the AOCI blocker is a pending scope change, not a lock`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
