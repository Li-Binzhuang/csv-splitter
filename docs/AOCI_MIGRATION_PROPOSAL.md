# AOCI 迁移提案（Legacy 单文件 → Volumes v1）—— 待 libingzhuang 一句话

**背景（一句话）**：12-04 的 scope 事务已完整落盘但收尾回执缺失；`resume` 被源守卫快照拒绝（期间 382 个文件变过）；
回滚是「不对称减法」（baseline 倒退 13 天、条目不动、ledger 被抹、且重建 baseline 仍需写入→死循环）。
**因此提案走迁移（加法）**。**本提案不执行任何写入**，等人批。

## 1. 做什么（按顺序执行；第 0 步先解锁）

```bash
# 0) 解锁：把 12-04 事务退回精确前像（清掉 recovery；恢复 aoci.txt/config/baseline/ledger 四件）
aoci --repo . scope rollback --transaction 0a79f0ab4aa589190dbfa7fc

# 1) 捕获不可变 Legacy + Baseline 前像（只读产出，不写正式资产）
aoci --repo . cognition migration snapshot --locale zh-CN --kind code --kind database

# 2) 生成语义映射模板（机器给词法坐标；语义归属由模型填）
aoci --repo . cognition migration mapping template --plan-file <plan.json> --snapshot-file <snapshot.json> --out-file <mapping.json>

# 3) 模型填写 mapping（把 Legacy 的 609 条条目映射到 Volume 身份 code:<仓库相对路径>），再校验覆盖率
aoci --repo . cognition migration mapping validate --plan-file <plan.json> --snapshot-file <snapshot.json> --candidate-file <candidate.json> --mapping-file <mapping.json>

# 4) 冻结精确写集合与运行时间（**仍不写正式资产**）
aoci --repo . cognition migration prepare --candidate-file <candidate.json> --mapping-file <mapping.json> --baseline-timestamp <RFC3339>

# 5) 人工批准（真实 TTY，绑定 Digest；**这一步只有你能做**）
aoci --repo . cognition migration approve --envelope-file <envelope.json> --actor libingzhuang

# 6) 正式落盘
aoci --repo . cognition migration apply --envelope-file <envelope.json> --approval-file <approval.json>
```

**会写 `aoci.code.txt` 吗？会。** 迁移把 Legacy 的条目重排为 Volume 布局：写 `aoci.txt`（Root + manifest）、`aoci.meta.txt`、
**重写 `aoci.code.txt`**（条目身份从「文件名」变成 `code:<仓库相对路径>`），并写 `baseline.json` / `ledger.jsonl` / `config.json`。
**不会**改任何业务源码；**不会**重新润色语义（映射只是搬家）。

## 2. 失败会怎样（**哪一步失败、退到哪**）

| 失败发生在哪一步 | 磁盘上发生了什么 | 退到哪 |
|---|---|---|
| 第 0 步 `scope rollback` 失败 | 仍是被 recovery 挡住的原样 | 原样停住，把错误原样记下（不试第三次）|
| 第 1 步 `snapshot` 失败 | 只生成中间 JSON | 删中间 JSON；正式资产零变化 |
| 第 2–3 步 `mapping template/validate` 失败 | 只生成/校验中间 JSON | 删中间 JSON；正式资产零变化 |
| 第 4 步 `prepare` 失败 | 冻结写集合失败（不写正式资产）| 删 `<plan/snapshot/mapping/candidate/envelope>.json`；正式资产零变化 |
| 第 5 步 `approve` 失败 | 未产生 approval artifact | 正式资产零变化；重跑第 5 步即可（需 TTY）|
| **第 6 步 `apply` 中途失败** | 事务已开始、部分字节落盘 | `aoci --repo . cognition migration rollback --transaction <迁移事务号>` → **精确 Legacy 字节** |
| **`apply` 已完成但要撤** | Volume 布局已落盘 | `aoci --repo . cognition migration reversal prepare/approve/apply`（要求完成后字节未被再改）|
| 以上都不可用（兜底）| — | apply 前先 `git commit`；`git checkout -- aoci.txt aoci.meta.txt aoci.code.txt .aoci/` 回到逐字节前像 |



1. **apply 之前失败**：`prepare` 明确「不写正式资产」；abort = 删掉 snapshot/mapping/candidate/envelope 这批 `<…>.json` 中间产物即可，正式资产零变化。
2. **中途失败（未完成迁移）**：`aoci --repo . cognition migration rollback --transaction <迁移事务号>`，
   把磁盘恢复到**精确 Legacy 字节**（按实际字节推导，不是"接近"）。
3. **已完成但需撤回**：`aoci --repo . cognition migration reversal prepare|approve|apply` —— 严格反转；
   仅当完成后资产字节**未被再改动**才符合资格，否则必须先 `git revert`/人工比对。
4. **兜底**：apply 前先提交一次 `git commit`（四件资产已在 git 里，一次提交即可让 `git checkout -- <files>` 回到逐字节前像）。

## 3. 做完怎么验（可执行，不靠观感）

1. `aoci --repo . status --deep` → `aligned: true`（不是"看起来对"）。
2. **MCP `aoci_overview`（check_only）** 取 `entry_count` 与 `index_sha256`：
   - **迁移前**（第 0 步 rollback 之后先记一次）：Legacy 条目数 = **609**（本提案用解析 `aoci.code.txt` 得到），
     把当时的 `index_sha256` 抄进本文件的占位符：`pre_index_sha256 = ______`；
   - **迁移后**：`entry_count ≥ 609`，且 `index_sha256` 与迁移前**不同**（证明布局真的变了），且 `governance_aligned: true`。
3. **MCP `aoci_search`** 查 `crates/cli/src/serve.rs` → 结果里的对象身份必须是 **`code:crates/cli/src/serve.rs`**
   （Legacy 是 `serve.rs` 裸文件名；见到带路径的身份，才算身份迁移成功）。
4. 抽查一条语义未丢：`aoci_get_entries` 取该条，`F/R/A/S` 非空且与迁移前内容一致（迁移只搬家）。

**验收边界（必须说清）**：这次迁移**不会**修复 30% 的陈旧语义（184/609 条old内容）。
迁移只是把「维护通路」打开；**迁移后仍需一次 maintain**（预计按批处理，需模型逐条重写，白天再做）。
若把「语义是否最新」当本次验收，**会误判成失败**。

## 批准与否决的理由都在这里

- **批准** = 允许上面 6 步执行（第 5 步需要你在 TTY 里点一次批准，`approve` 会生成绑定 digest 的 approval artifact）。
- **否决** = 保持现状：AOCI 写通路继续关闭，索引继续以每天新增改动的速度漂移（今天已是 30%）。

## 如果批了：第 1 天 / 第 1 周能看到什么

- **第 1 天**（六步走完）：`aoci_overview` 的 check_only 返回 **`entry_count >= 609`**（迁移前 609），且 `index_sha256` 与第 0 步后抄下的 `pre_index_sha256` 不同；`aoci_search "serve.rs"` 的结果身份是 **`code:crates/cli/src/serve.rs`**。**对应第 3 步 mapping 的覆盖率校验 + 第 6 步 apply；第 5 步 approve 是前置。**
- **第 1 周**（在那次 maintain 之后；迁移本身不修 30% 陈旧语义）：只核对一个对象——`aoci_get_entries` 取 **`code:crates/cli/src/serve.rs`**，它的 S 里出现今天新增的 **`/verify`** 路由；若 maintain 还没走到这个对象，这条就是**未达成**，不是「接近达成」。

## 不批会怎样

1. **索引已经在骗人（量的）**：609 条里 **184 条**与 12-04 后改过的文件同名，占 **30%**；`serve.rs`、`BUG_CLASSES.md` 正是这两周改得最狠的对象，条目里写的仍是 12-04 前的职责与契约——现在按它读设计，会把旧事实当权威。
2. **再放一周（估的）**：按 12-04 以来 **382 个文件名 / 13 天 ≈ 29 个/天**的速率，一周再触约 **200 个文件名**；线性外推同名漂移约 **30% → 35–40%**，但热文件已被反复改，实际会低于这个数——这是**估的**，不是量的。
3. **不批的替代（判断）**：可以「只读、不再依赖索引」——在 `AGENTS.md` 顶部加硬警告，并把本仓库从 aoci-mux 配置移除，代价是**以后没有语义检索**，只能 grep/读源码，每个新会话重建上下文更慢；只加警告不行，因为**警告拦不住工具调用**，工具仍会被下一个 agent 调起。
4. **最迟什么时候（判断）**：**不是字节上的不可恢复**——Legacy 字节与 git 都在，迁移随时能做；但拖过约**两周**（到 12-31 前后），同名漂移过半、改名的文件更多，迁移就不再是「只搬家」，而要重写大量语义并处理孤儿条目，proposal 的成本与验收边界随之作废。
5. **所以**：否决不是「等一等」，是接受索引继续当权威误导且每天更贵；**建议在 12-31 前决定**——批准则按六步把维护通路打开，否决则按第 3 条降级为「只读源码」并承担没有语义检索的代价。

## 状态

**待批（2026-12-18）**。批或否之后，把这一行改成「已批（日期）」或「已否（日期，理由）」。
