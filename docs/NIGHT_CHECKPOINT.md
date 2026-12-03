# csvx 夜间检查点（2026-12-03 18:28）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1589**：区 LO：跨域拿不到长度，续传才会「假成功」, fix, accepted
  - 证据：验收：`crates/cli/tests/serve.rs::a_cross_origin_download_can_read_its_size_and_name` 通过（serve 套件 **205 passed**）
  - 证据：前端全套 **855/855**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **213.8s**，`ui-e2e ok 17.6s`、`ui-visual ok 12.4s`）
  - 证据（待核）：| `curl -D-` `/rows` | 同名头**只有 1 条**（没重复） |
- **Round 1588**：区 LN：续传原来根本没在续，靠「重下」蒙对了, fix, accepted
  - 证据：验收：`frontend/tests/zipdownload.test.mjs` **9/9**（新增「缝合两代归档必被拒」）、前端全套 **855/855**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **209.4s**，`ui-e2e ok 17.6s`、`ui-visual ok 12.4s`）
  - 证据（待核）：三、**实测（Node 直连后端，可复现）**：第一次取整包 → 改 `mid.csv` 第 6 行 → `Range: bytes=371000-` 得到 **206**、尾段 **1,101,350** 字节 →
- **Round 1587**：区 LM：取消不再白下载，续传要能证明整包没坏, feat, accepted
  - 证据：验收：`frontend/tests/zipdownload.test.mjs` **7/7**（新增 Range/resume/校验 4 条）、前端全套 **853/853**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **207.0s**，`ui-e2e ok 17.6s`、`ui-visual ok 12.3s`）
  - 证据（待核）：一、**先查前提**：`/export?archive=zip` 对 `Range: bytes=100-199` 返回 **206 + Content-Range: bytes 100-199/1472567**——

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 33% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LP 下载文件名与服务端一致
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 LX 分卷导出的类型有损
- [ ] 区 LY 分卷导出的 ZIP 入口
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**3**
- 工作区：有未提交改动

## 最近提交

- `77443069 test(serve): read the expose list without a useless format!`
- `7e227fe4 fix(serve): a cross-origin download can read its size, range and file name`
- `f763be5a docs(aoci): index the resume correction`
- `f80a57e2 docs: the resume round that found the resume was fake`
- `7c135143 fix(export): resume works without a Content-Length, and a bad stitch is never saved`
- `1be09a74 docs(aoci): index the resume and verification path`
- `28c43f09 docs: the resume round, and the false alarm it almost shipped`
- `71c9b940 feat(export): a cancelled pack resumes from where it stopped, and is verified before saving`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
