# Night Queue / 待用户决策

夜间静默窗口不自行决定、留到白天的事项：

- xlsx 格式是否解禁；
- xlsx 读路径是否迁移到 calamine：涉及新增 crate、离线 vendor、License/供应链审查；方案见 `docs/XLSX_ENGINE.md`；
- 目标演进：`update_goal edit` 需要直接人类轮次，当前 goal 仍停在 xlsx 导入审计（revision 8）；

- 商业化定价 / license / 遥测；
- 删除用户文件、不可逆迁移、force push；
- 需要产品取舍的界面/交互方向。
- 目标是否收尾：硬约束「无 GUI」与目标里的「薄前端」存在冲突；现有 opt-in 网页 viewer 是否算薄前端，需你白天裁决。两条路与验收见 `docs/THIN_FRONTEND_PLAN.md`。

> 夜间只记录，不执行；白天由用户决定。

## 2026-12-07 · 兜底自动化的失败代价（需用户决定）

事实：自动化每轮失败要烧满平台 timeout（实测 64 分钟），12-05..12-07 共 67 次运行、末次以 `automation run timeout` 结束，日志里是 `llm/retry` 循环。
prompt 已经改成「20 分钟时间盒 + 最多重试 2 次 + 第 1 分钟先 commit」，但这些约束**只在 turn 开始后生效**；端点抖动时循环发生在第一个 turn 之前。

可选方案（都会改到用户的模型/费用策略，故未擅自执行）：
1. 再加一条自动化，用另一个提供方（如 `deepseek-account/deepseek-flash`）错开 60 分钟，触发条件写「最近 90 分钟无提交才动手」；
2. 接受现状，靠人在线时推进；
3. 若有平台配置能调 run timeout，把它降到 15 分钟（我在 `automation_update` 里没找到该字段）。
