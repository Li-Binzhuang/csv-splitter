# 技术细节漏到用户脸上：一张表（2026-12-18 白天）

**范围**：`frontend/src` 里**用户可见的文案**（`setNotice` / `setError` / `throw` 到提示 / `message` / `hint` / `title`）。
**三类**：接口路径、裸技术词（`HTTP 400/409/500`、`null`、`undefined`、`NaN`、`fetch`、`Request`）、以及**原因已说明后还追加的「重试」建议**。
**只改文案，不改逻辑。**

## 改了的 10 处

| # | 位置 | 类型 | 改前原文（用户看到的） | 现在 | 状态 |
|---|---|---|---|---|---|
| 1 | `frontend/src/lib/api.ts:391` | 裸状态码 | `HTTP ${response.status}` | `服务端拒绝了请求，但没有给出可读原因` | 已改 |
| 2 | `frontend/src/components/ExportColumnsDialog.tsx:63` | 裸状态码 | `导出失败：HTTP ${response.status}` | `导出失败：服务端没有给出可读原因；再导一次，若还失败把这句话发给我们` | 已改 |
| 3 | `frontend/src/components/DataTable.tsx:1048` | 裸状态码 | `导出失败：HTTP ${response.status}` | 同上（导出重试保留）| 已改 |
| 4 | `frontend/src/components/DataTable.tsx:2573` | 裸状态码 | `HTTP ${response.status}`（分卷下载失败时）| `下载这一卷失败：服务端没有给出可读原因；可以重试这一卷，或改用一次导出整表` | 已改 |
| 5 | `frontend/src/components/DataTable.tsx:4233` | 裸状态码 | `HTTP ${response.status}`（首屏示例导出）| `示例导出失败：服务端没有给出可读原因；可以先打开完整表再试` | 已改 |
| 6 | `frontend/src/lib/reportpaths.ts:53` | 裸状态码 | `生成报表失败：HTTP ${status}（…）` | `生成报表失败：<服务端原因>——<下一步>`；两者都没有时 `……没有给出可读原因；先缩小范围再试` | 已改 |
| 7 | `frontend/src/lib/filteredexport.ts`（5xx 分支）| 裸状态码 | `打包失败：HTTP ${status}（服务端：…）` | `打包失败：服务端自己出错了（不是你的筛选或列的问题；服务端说：…）——可以先逐卷下载。` | 已改 |
| 8 | `frontend/src/lib/filteredexport.ts`（兜底）| 裸状态码 + 无信息重试 | `打包失败：HTTP ${status}，请稍后重试或逐卷下载。` | `打包失败：服务端没有给出可读原因——可以先逐卷下载；仍失败就把这句话发给我们。` | 已改 |
| 9 | `frontend/src/components/InsightsPanel.tsx:172` | 裸技术词 | 图表点标题里的 `null` | `—` | 已改 |
| 10 | `frontend/src/lib/errors.ts` 409 兜底 | 无信息建议 | `刷新一下再看最新值` | `服务端没有说清冲突在哪里；先刷新看最新值，再改一次` | 已改 |

## 只记不改（仍欠的）

| # | 位置 | 类型 | 现状 | 为什么留 |
|---|---|---|---|---|
| 11 | `frontend/src/lib/errors.ts` 400 兜底 | 技术词「字段」 | `检查请求里的字段` | 这是**程序侧参数**，不是用户数据；改它需要先想清「界面自己发错了」该怎么向用户交代 |
| 12 | `frontend/src/lib/errors.ts` 500 兜底 | 无信息重试 | `后端出错了，重试一次` | 原因（后端出错）已说明，重试是合理出口；是否再补「不知道具体原因」留到与提案一起定 |
| 13 | 全文件注释里的 `HTTP 400` | 非用户可见 | 6 处注释（记录历史修复）| 不进界面；保留它，代码审读时知道为什么这么改 |

## 计数（`grep`，用户可见构造）

```text
# 裸技术词（HTTP 状态码 / "null"）出现在用户文案构造里
git grep -nE 'setNotice|setError|throw new Error|message:|hint:' b038cb975 -- frontend/src \
  | grep -E 'HTTP [0-9]|HTTP \\$\\{|`HTTP|"null"' | wc -l   # 改前：5 行命中（人工逐处核对共 10 处）
git grep -nE 'setNotice|setError|throw new Error|message:|hint:' -- frontend/src \
  | grep -E 'HTTP [0-9]|HTTP \\$\\{|`HTTP|"null"' | wc -l   # 改后：0
```

**全文件（含注释）的同一 pattern**：改前 13 行 → 改后 6 行；**剩余 6 行全是注释**，不在界面上。

**接口路径**：用户文案里 **0 处**（本轮开始时就是 0；`bc3ce6178` 已清掉 `/journal` 与「稍后重试」两处）。文件里仍有 API 常量表与注释提到路径，不计入用户可见。

**结论**：用户可见的**接口路径 0、裸状态码 0、裸 `null` 0**；「重试」建议只剩具体出口（重试这一卷 / 逐卷下载 / 再导一次），
**没有「原因已说明还让人干等」的句子**。剩下两条（#11、#12）留给白天一起裁决。
