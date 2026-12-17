# CLI 失败消息的「同一件事，几种说法」（2026-12-17 抽样）

**方法**：给每条命令一个**不存在的输入路径**，把 stderr 的**第一行原文抄下来**（不是凭印象写「大概是英文」）。

## 抽样原文（改前）

| 命令 | 原文（第一行） | 类别 |
|---|---|---|
| `filter` | `error: No such file or directory (os error 2)` | **裸 errno** |
| `convert` | 同上 | **裸 errno** |
| `sort` | 同上 | **裸 errno** |
| `dedupe` | 同上 | **裸 errno** |
| `groupby` | 同上 | **裸 errno** |
| `pivot` | 同上 | **裸 errno** |
| `columns` | 同上 | **裸 errno** |
| `lookup` | 同上 | **裸 errno** |
| `gate` | 同上 | **裸 errno** |
| `edit export` | 同上（用改动前的构建实测） | **裸 errno** |
| `split` | `error: input not found: /tmp/…/nope.csv` | 英文句（无 errno） |

## 分类结论

- **裸 errno：10 条**（同一件事 `ENOENT`，用户看到的是 `os error 2`）；
- **英文句：1 条**（`split`）——它比裸 errno 好，但仍与其余命令不同语言；
- **中文句：0 条**（这一类的失败此前**没有一个中文说法**）。

## 定下的规则（只处理这一类）

> **面向用户的句子用中文；括号里可以给机器标识（如 `exit 2`）；不允许裸 errno 直接给人看。**

**只改「裸 errno」与「英中混」这两类**；其余文案债务（服务端 4xx 英文串等）**记队列**，不在这一轮动。

## 改法：一个共享句子，十一条命令共用

`crates/cli/src/cli_support.rs` 新增 `check_input_exists`，每条命令在解析完输入后立即调用：

```
error: 找不到输入文件：/tmp/…/nope.csv
hint: 检查路径是否拼错；`csvx files` 可以列出目录里有哪些文件
```

**改前 / 改后一眼看**：

```
- error: No such file or directory (os error 2)
+ error: 找不到输入文件：/tmp/…/nope.csv
```

**实测**：11 条命令（filter/convert/sort/dedupe/groupby/pivot/columns/lookup/split/gate/edit export）第一行**逐字相同**；
回归 `a_missing_input_file_is_named_the_same_way_everywhere`（同时断言 stderr 里**不再出现** `os error` / `No such file`）。

**未改的**：其余失败类（参数缺失、值被改过、权限、xlsx 损坏…）仍是各自现状；这一轮只清「裸 errno」这一层——
文案债务一次只清一层，否则会在两百处消息里失去「每一条都验过」的节奏。

## 第二层：`serve` 的 HTTP 响应体（2026-12-17 白天）

**抽样原文（改前，实测）**：

| 路由 | 失败 | 原文 |
|---|---|---|
| `/sheet` `/xlsx` `/rows` `/stats` `/report` `/export` | 文件不存在 | `{"error":"no such file inside the served directory","parameter":"path","hint":"pass path=<relative path inside the served directory>"}` |
| `/sheet` `/stats` `/rows` | 文件不可读 | `{"error":"Permission denied (os error 13)"}` |
| `POST /edit` | 文件不可读 | 同上 |
| `/export` | 文件不可读 | `{"error":"无法解码这个文件的编码：Permission denied (os error 13)","parameter":"request"}`（**中英混 + 裸 errno**）|

**改后**：文件不存在在 6 个 GET 路由 + `POST /edit` 上是**逐字相同**的一句：

```
{"error":"找不到这个文件","parameter":"path","hint":"path 用「目录内的相对路径」"}
```

文件不可读（`/sheet` `/stats` `/rows` `/export` `/edit`）：

```
{"error":"没有权限读取这个文件（错误码 13）"}
```

目录 / 越界也各收成一句：`这是一个目录，不是文件`、`这个路径在服务的目录之外`。

**一个被测试抓到的坑（值得记）**：第一版把**所有** `io::Error` 的 `to_string()` 都换成了中文映射，
结果 SQL 语法错误和分组上限错误的**真正原因**被吞成 `读写失败（InvalidInput）`（`serve` 6 条测试当场红）。
现在**只翻译带 `raw_os_error` 的操作系统错误**，其余 io 错误原样保留诊断——**「改语言」不能顺手把「错在哪」删掉**。
回归：`http_path_failures_speak_one_chinese_sentence_across_routes`（`serve` 234）。

**仍未改（下一层）**：`unknown parameter`、`the file … is not there`、SQL/group 的英文 hint 等——
它们属于「英文句」而非「裸 errno / 英中混」，按一次一层的节奏留下。

## 前端把这句中文怎么显示（2026-12-17 傍晚，浏览器实测）

`serve` 返回中文不等于用户读到中文干净的句子——还要看前端怎么拼。

**实测 1（文件不存在，改前）**：删掉已打开的表再点它，界面上那一行是

```
找不到这个文件检查请求里的字段重试
```

**没有 JSON、没有引号、没有 `undefined`**，但 `strong`（消息）与 `span.hint`（提示）都是行内元素，
**两句直接粘在一起**，读成一句话。已修：中间加 ` — `（`DataTable.tsx` 的 `state === "error"` 分支）。

**实测 2（没有权限，422）**：改前消息已干净，但 hint 是 422 的通用句「现有数据无法满足这个条件」——
**权限被拒不是「数据条件不满足」**。已修：`errors.ts` 的 422 分支对含「没有权限」的消息给
「检查这个文件的权限，或用文件的所有者账号打开」。

**改后浏览器里的原文**：

```
没有权限读取这个文件（错误码 13） — 检查这个文件的权限，或用文件的所有者账号打开重试
```

（末尾「重试」是旁边的按钮。）**判据达成：干净中文、有分隔、无 JSON/引号/`undefined`。**
回归：`frontend/tests/errors.test.mjs` 的权限 hint 用例。
