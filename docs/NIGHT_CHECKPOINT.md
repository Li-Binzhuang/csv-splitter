# csvx 夜间检查点（2026-12-02 10:43）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1488**：区 HX 前端源码也用同一份端点清单，feat, accepted
  - 证据：验收：`frontend/tests/paths.test.mjs` **3/3**（生成副本与清单逐条一致、常用路径值正确、路径唯一且全部以 `/` 开头）
  - 证据：`check_filteredit_e2e` **71/71**、`check_notice_e2e` **4/4**
  - 证据（待核）：前端 **628/628**
- **Round 1487**：区 HW 端点清单集中定义并对照服务端校验，feat, accepted
  - 证据：Python 侧 `scripts/bench_ui_paths.py` 也读同一份清单，并新增端点自检模式（**2 条**：核心路径齐、路径不重复），入口是 `scripts/bench_ui_paths.py --self-test-endpoints`
  - 证据：回归：`node frontend/scripts/lib/preflight.mjs --self-test` **7/7**（新增「杜撰路径被抓」）
  - 证据：`scripts/bench_ui_paths.py --self-test` 仍 0 失败
- **Round 1486**：区 HV 预检推广到 benchmark + 预检自带自测，feat, accepted
  - 证据：自测入口：`node frontend/scripts/lib/preflight.mjs --self-test`
  - 证据：并加自测入口（`npm run test:preflight`，即 `scripts/lib/preflight.mjs --self-test`）：按需起临时 HTTP 服务模拟 serve/Chrome，跑 6 条断言
  - 证据：`check_filteredit_e2e` **71/71**

证据计数：可核查 8 条 / 待核 1 条
证据趋势：当前 11%，上次 0% ↑，近 8 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 HY 端点探测纳入 CI
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `2ba15da7 refactor(frontend): name the API paths once, from the shared manifest`
- `6cf73169 docs(aoci): index the endpoint manifest`
- `48f4cfaf test(scripts): keep every HTTP path in one manifest the server can confirm`
- `0915d65f docs(aoci): index the self-testing preflight`
- `c6e455d2 docs(progress): name the script next to its self-test flag`
- `25e1d8e8 test(scripts): let the preflight test itself, and point it at the real listing`
- `f652e1f1 docs(aoci): index the harness preflight`
- `1bb22bc2 test(frontend): check the harness wiring before waiting thirty seconds for it`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
