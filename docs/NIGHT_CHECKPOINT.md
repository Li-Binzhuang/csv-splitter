# csvx 夜间检查点（2026-12-03 18:41）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1591**：区 LQ：命名契约两边本来就一致，把它钉成测试, test, accepted
  - 证据：实测：`crates/cli/tests/serve.rs` **207/207 passed**（16.2s）
  - 证据：`{stem}-gbk.csv`），由 `filteredexport.test.mjs` 守住
  - 证据：前端：`npm test` **856/856 passed**（5.4s）
- **Round 1591**：区 LQ 四条下载路由统一命名 + 区 LY 陈旧项关闭，fix, accepted
  - 证据：实测：`crates/cli/tests/serve.rs` **207/207 passed**（16.2s）
  - 证据：`{stem}-gbk.csv`），由 `filteredexport.test.mjs` 守住
  - 证据：前端：`npm test` **856/856 passed**（5.4s）
- **Round 1590**：区 LP：两套命名并存，且中文名在响应头里会被打歪, fix, accepted
  - 证据：验收：`crates/cli/tests/serve.rs::a_non_ascii_name_travels_in_both_forms` 通过（serve 套件 **206 passed**）
  - 证据：`frontend/tests/zipdownload.test.mjs` **10/10**、`frontend/tests/exportparts.test.mjs` **12/12**、前端全套 **856/856**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **223.7s**，`ui-e2e ok 20.5s`、`ui-visual ok 12.4s`）

证据计数：可核查 9 条 / 待核 0 条
证据趋势：当前 0%，上次 22% ↓，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LR 单文件导出的浏览器下载路径
- [ ] 区 LS 前端自拼的下载名收敛
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 LX 分卷导出的类型有损
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `800e0523 test(export): pin the export name contract on both sides`
- `9cd53c88 docs(aoci): index the naming rule`
- `bbc46d16 style: rustfmt the new disposition test, and record the round`
- `65e0d5d8 docs(export): close LQ and the stale LY, open LS; drop a stale date claim`
- `ca2ff44c fix(serve): every export route names a Chinese sheet the same way`
- `5539d2b2 fix(export): one naming rule for the archive, and non-ASCII names survive the trip`
- `b3bd769a fix(serve): a Chinese download name survives as filename* (RFC 5987)`
- `112f6cf2 docs(aoci): index the exposed download headers`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
