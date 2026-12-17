# 会写到「用户指定路径」的命令（12-17 白天普查）

> **一句话总结（2026-12-17 最终）**：**「用户指定输出路径」这一类里，已没有已知的开口**——
> 单文件写出的命令全部默认拒绝同名覆盖；目录写出（`extract`、`convert --all-sheets`）按目录规则：**目录可存在、里面同名文件默认拒绝**。
> 只剩**故意允许覆盖的衍生物**（`.idx`/`.blocks`/journal）。
> 注：**这一页的类别判过一次错**（把 `partition` 当成目录、把 `split` 当成目录），更正记录见文末。**

> **加新的写路径之前：先说清它写出几个文件、写到哪；再决定它属于哪一类；最后套那一类的规则。**
> （先分类、再套规则——顺序反了，就会像这张表一样先修后审计，多绕一圈。）

**三个类别，只允许这三种**：① 单文件；② 目录（一次写一堆文件）；③ 我们自己的衍生物（允许覆盖，故意）。
下面每一行的类别都写「实际写出几个文件到哪」的事实，不按命令名猜。

两问：**同名会不会静默覆盖？现在拒了吗？**

## 清单

| 命令 | 类别（实际写出的事实） | 现在的行为 | 状态 |
|---|---|---|---|
| `edit export -o` | **单文件**（一个 csv/tsv/json/ndjson/xlsx 到 `-o`） | 默认**拒绝**（码 2 + `already exists` + `hint: pass --overwrite…`）；加开关才覆盖并 `note: overwriting` | ✅ 已收口 |
| `filter -o` | **单文件** | 同上 | ✅ 已收口 |
| `sort -o` / `dedupe -o` / `groupby -o` / `pivot -o` / `columns -o` / `lookup -o` | **单文件**（各一个 csv） | 同上（同一句措辞） | ✅ 已收口 |
| `convert -o`（csv/tsv/ndjson/parquet/xlsx） | **单文件** | 默认拒绝（码 2，同一措辞）；`--overwrite` 才替换并 `note: overwriting existing` | ✅ 已收口 |
| `convert --all-sheets -o` | **目录**（<out>/<sheet>.csv 多个文件） | 目录可存在，**里面同名 csv 默认拒绝**（写每个 sheet 前查），`--overwrite` 才替换 | ✅ 已收口（**目录规则**）|
| `concat -o` / `merge -o` | **单文件**（各一个表） | 都**默认拒绝**（`78e37aa9f` / `b595fbb30`），`--overwrite` 才替换 | ✅ 已收口 |
| `extract -o` | **目录**（一个归档里的多个文件） | 目录可存在、目录内同名文件默认拒绝（先解到临时目录再逐文件判定） | ✅ 已收口 |
| `report -o`、`chart -o` | **单文件**（md/html/xlsx、html/json 各一个） | 默认拒绝（`f4b33e44e` / `a414334c2`） | ✅ 已收口 |
| `gate -o` | **单文件**（一个 JSON 报告；目录模式也只写这一个聚合报告） | 默认拒绝（本轮），`--overwrite` 才替换 | ✅ 已收口 |
| `partition --out` | **单文件**（一个归档 tar/zip/zst；`run_partition` 只写 `output_path`） | **默认拒绝**（`b248ea0f4`），`--overwrite` 才替换 | ✅ 已收口（原判「目录」是错的）|
| `split -o` | **单文件**（`splitter.rs` 把 `compressed[0]` rename 到 `output_path`，zip/tar 也 pack 到该路径） | **默认拒绝**（`--overwrite` 才替换），普通分卷与 `--by-column` 两条路径都拦 | ✅ 已收口（**单文件规则**）|
| `index --out`（`.idx`） | **衍生物**（我们自己的索引，一个文件） | 两次都码 0、无提示——**故意允许覆盖** | ✅ 故意允许（写明） |
| `.blocks` 分块缓存、`.journal`、`.journal.redo` | 否（我们自己放旁边） | 覆盖正常 | ✅ 故意允许（写明） |

## 本轮改了什么

六个 CSV 写出命令（`sort` / `dedupe` / `groupby` / `pivot` / `columns` / `lookup`）统一：

```
error: <path> already exists; refusing to overwrite it
hint: pass --overwrite to replace it, or choose a different -o path
```

- **措辞与 `export` / `filter` 完全一致**（同一句，不另写）；
- `--overwrite` 时才替换，并保留 `note: overwriting existing …`；
- **顺序**：先挡「写回输入文件」（那条措辞更具体：`refusing to write over the input file`），再挡同名覆盖；
- 回归 `csv_writers_refuse_to_overwrite_with_one_consistent_wording`（六条命令各跑两次 + 一次 `--overwrite`）。

## 为什么衍生物允许覆盖

`.idx` / `.blocks` / journal 系列是**我们自己放在底稿旁边的索引与日志**：它们的正确性由「内容是否最新」定义，
旧的被新的替换是**更新**而不是**丢失用户数据**。**这条是故意的**，写在这里，免得以后有人把它当漏洞。

## 后续：**这一页上的命令全部收口了**

`split` 走单文件规则、`convert --all-sheets` 走目录规则，均已实测（第二次码 2、`--overwrite` 码 0）。
若将来新增写出命令：**先判断它实际写几个文件**（这页的教训：命令名不等于写出形状），再套对应规则；
`WRITE_TARGETS.md` 与 `REFUSAL_AUDIT.md` 同时更新，才算接入。

## 决定：**目录写出**的「已存在目录」算不算覆盖（2026-12-17 白天）

> 这条决定原本挂在 `partition`/`split` 名下；类别复核后发现**它们是单文件归档**，不适用。
> 决定本身没错，**适用对象**变成了 `extract`（已按此实现）与 `convert --all-sheets`（待实现）。

**结论：目录是容器，不算覆盖；目录里的同名文件算。**
- **允许写进已存在的目录**（不要求目录为空）；
- **目录内已有同名文件时拒绝**，措辞与其他写出命令完全相同（`already exists` + `--overwrite` + 换个 `-o`）；
- `--overwrite` 同时放开这两层（不清空目录，只替换同名文件）。

**两条理由（两面的说法都要看）**：

1. **「算覆盖」这一面的理由**：一个已有目录里可能混着上一次的产物；再写一次，新旧文件混在一起，
   用户分不清哪份是这次的结果——**这确实是风险**。所以**同名文件必须拒绝**（否则旧的会被无声替换）。
2. **「不算覆盖」这一面的理由**：目录本身**没有内容语义**，它只是容器；若要求「目录必须不存在」，
   每次重跑都要先删/改名目录（或换个名字），比风险更烦，而且**会把「目录里旧分区的残留」这个真问题藏起来**。
   分区文件名由数据决定（`city=paris.csv`），**逐个文件可判断、可拒绝**，粒度比整目录更准。

**因此**：把判断下沉到文件级，比在目录级一刀切更接近「同名冲突要么提示、要么加序号」的原意。
**未实现**：需要在 `partition` / `split` 的分区写循环前查同名文件，并接同一句措辞。
文件级命令里，`concat`/`merge`/`extract`/`report`/`chart`/`gate` **全部收口**；仅剩目录类 `partition`/`split`（规则已定、待实现）。


## 将来可能要放宽的一行（2026-12-17 收尾时记下）

**`convert` 是最可能挡太严的一条**：`convert a.csv --format xlsx -o out.xlsx` 在**脚本/定时任务里循环重跑**时，
`out.xlsx` 是**构建产物**而不是用户的数据——以前静默覆盖，现在默认拒绝会让这类脚本中断（必须加 `--overwrite`）。
**现在不改**：显式覆盖的代价低，误删的代价高；而且脚本里加一个开关是一次性的。
**若将来确实有用户这么用**，两条可能的放宽：① 只对「本次运行刚写的文件」放行（不可靠，不做）；② 提供
「输出目录 + 自动加序号」模式（可预测性差，慎做）。**暂未发现有别的命令挡得太严。**

## 第三档清单（2026-12-17 收口）：**文件级命令全部关闭**

**`concat`（`78e37aa9f`）、`merge`（`b595fbb30`）、`report`（`f4b33e44e`）、`chart`（`a414334c2`）、`extract`（本轮目录规则）已全部收口**，
**`gate` 本轮也收口**（`refuse_existing_output` + `--overwrite` + 同一句措辞 + 表驱动/单条测试）。**至此「用户指定输出路径」全部默认拒绝同名覆盖。**

| 命令 | 现在会怎样（实测） | 要不要关 | 结论与理由 |
|---|---|---|---|
| `concat -o` | 第二次**退出 0**、无任何提示 → 静默替换 | **已关（2026-12-17）** | 产物是**数据文件**（合并后的表），覆盖＝丢数据；已接 `refuse_existing_output`，测试 `concat_refuses_to_overwrite_an_existing_file`（4/4 通过） |
| `merge -o` | 默认拒绝（`b595fbb30`），`--overwrite` 才替换 | ✅ 已收口 |
| `extract -o`（目录） | **目录允许已存在；目录内同名文件默认拒绝**（`566` 回归），`--overwrite` 才替换 | ✅ 本轮对齐（与 partition/split 同一决定）|
| `report -o`（md/html/xlsx） | 默认拒绝（`f4b33e44e`），`--overwrite` 才替换 | ✅ 已收口 |
| `chart -o`（html/json） | 默认拒绝（`a414334c2`），`--overwrite` 才替换 | ✅ 已收口 |
| `gate -o`（json） | 默认拒绝（本轮），`--overwrite` 才替换 | ✅ 已收口 | 同上；gate 报告常被归档对比，更需要显式 |

**为什么这六个不享受 `.idx` 那种豁免**：豁免只给**我们自己挑名字、放在底稿旁边**的衍生物（`.idx`/`.blocks`/journal——
覆盖是「更新」）。这六个写的是**用户亲手打的路径**，和 CSV 写出命令同一类，所以同一规矩。

**下一轮做法**：每条命令加 `--overwrite`，在写之前接 `refuse_existing_output`，措辞**逐字复用**；
测试各一条（默认拒绝码 2 + `--overwrite` 码 0）。
**进度**：`concat`（`78e37aa9f`）/ `merge`（`b595fbb30`）/ `report`（`f4b33e44e`）/ `chart`（`a414334c2`）/ `extract`（目录规则）/ `gate`（本轮）**全部已关**；仅剩目录类 `partition`/`split`（规则已定、待实现）。

## 类别更正记录（这张表判错过，留证）

**这是整页最重要的一段**：类别一错，规则就会被套到错的对象上（`extract` 差点因此发明第三套规则）。

| 命令 | 原判 | 实为 | 依据（代码事实） |
|---|---|---|---|
| `partition` | 目录类（待定） | **单文件归档** | `PartitionConfig { output }` 指向一个归档；执行后只 `expected.exists()` 一个文件；`b248ea0f4` 已按单文件规则收口 |
| `split` | 目录类（待定） | **单文件归档** | `crates/core/src/splitter.rs`：压缩产物 `compressed[0]` 被 `rename` 到 `output_path`；zip/tar 也 `pack_*` 到该路径 |
| `convert` | 单文件 | **两种模式**：普通模式单文件（已关）；`--all-sheets` 是**目录里的多个 csv**（同名仍静默覆盖） | `convert.rs` 的 `--all-sheets` 分支 `create_dir_all(&out)` 后对每个 sheet 写 `<out>/<sheet>.csv` |
| `extract` | 目录类 | **目录**（正确） | 一个归档解出多个文件；先解到临时目录，逐文件判同名 |

**教训**：命令名像什么，不等于它写什么。`partition` 的名字像「分目录」，写的是一个归档；`split` 也一样。
