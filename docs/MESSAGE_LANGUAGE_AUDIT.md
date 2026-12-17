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
