# csvx 夜间检查点（2026-12-02 10:32）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1486**：区 HV 预检推广到 benchmark + 预检自带自测，feat, accepted
  - 证据：自测入口：`node frontend/scripts/lib/preflight.mjs --self-test`
  - 证据：并加自测入口（`npm run test:preflight`，即 `scripts/lib/preflight.mjs --self-test`）：按需起临时 HTTP 服务模拟 serve/Chrome，跑 6 条断言
  - 证据：`check_filteredit_e2e` **71/71**
- **Round 1485**：区 HU E2E 夹具根/端口的预检，feat, accepted
  - 证据：回归：`check_filteredit_e2e.mjs` **71/71**、`check_notice_e2e.mjs` **4/4**、`check_oldsrv_e2e.mjs` **7/7**（三条都先打印 preflight ok）
- **Round 1484**：区 HT 提示条计时规则的端到端观察，feat, accepted
  - 证据：新增 `frontend/scripts/check_notice_e2e.mjs`（`npm run test:notice`），在独立 Chrome target 里走真实路径
  - 证据：验收：`npm run test:notice` **4/4**（修复版）/ **3/4**（旧版）
  - 证据：`npm test` **625/625**

证据计数：可核查 7 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 6 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 HW 端点常量集中定义
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `c6e455d2 docs(progress): name the script next to its self-test flag`
- `25e1d8e8 test(scripts): let the preflight test itself, and point it at the real listing`
- `f652e1f1 docs(aoci): index the harness preflight`
- `1bb22bc2 test(frontend): check the harness wiring before waiting thirty seconds for it`
- `4b82dd85 docs(aoci): index the notice timing check`
- `e41bb12a test(frontend): watch the notice survive being repeated, and prove the check bites`
- `b4234c4b docs(aoci): index the notice rules`
- `4f930850 fix(frontend): restart the notice countdown when the same line is shown again`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
