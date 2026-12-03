# csvx 夜间检查点（2026-12-03 18:35）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1591**：区 LQ 四条下载路由统一命名 + 区 LY 陈旧项关闭，fix, accepted
  - 证据：实测：`crates/cli/tests/serve.rs` **207/207 passed**（16.2s）
  - 证据：`{stem}-gbk.csv`），由 `filteredexport.test.mjs` 守住
  - 证据：前端：`npm test` **856/856 passed**（5.4s）
- **Round 1590**：区 LP：两套命名并存，且中文名在响应头里会被打歪, fix, accepted
  - 证据：验收：`crates/cli/tests/serve.rs::a_non_ascii_name_travels_in_both_forms` 通过（serve 套件 **206 passed**）
  - 证据：`frontend/tests/zipdownload.test.mjs` **10/10**、`frontend/tests/exportparts.test.mjs` **12/12**、前端全套 **856/856**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **223.7s**，`ui-e2e ok 20.5s`、`ui-visual ok 12.4s`）
- **Round 1589**：区 LO：跨域拿不到长度，续传才会「假成功」, fix, accepted
  - 证据：验收：`crates/cli/tests/serve.rs::a_cross_origin_download_can_read_its_size_and_name` 通过（serve 套件 **205 passed**）
  - 证据：前端全套 **855/855**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **213.8s**，`ui-e2e ok 17.6s`、`ui-visual ok 12.4s`）
  - 证据（待核）：| `curl -D-` `/rows` | 同名头**只有 1 条**（没重复） |

证据计数：可核查 8 条 / 待核 1 条
证据趋势：当前 11%，上次 22% ↓，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LS 前端自拼的下载名收敛
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 LX 分卷导出的类型有损
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `65e0d5d8 docs(export): close LQ and the stale LY, open LS; drop a stale date claim`
- `ca2ff44c fix(serve): every export route names a Chinese sheet the same way`
- `5539d2b2 fix(export): one naming rule for the archive, and non-ASCII names survive the trip`
- `b3bd769a fix(serve): a Chinese download name survives as filename* (RFC 5987)`
- `112f6cf2 docs(aoci): index the exposed download headers`
- `09fe1715 docs: the cross-origin headers round`
- `77443069 test(serve): read the expose list without a useless format!`
- `7e227fe4 fix(serve): a cross-origin download can read its size, range and file name`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
