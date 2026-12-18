# 等你的两件事（约 3–4 分钟）

只有两件，都不需要读代码。

## 1. 批 AOCI 提案（约 2 分钟）

**你要做什么**：打开 `docs/AOCI_MIGRATION_PROPOSAL.md`，读开头三行 + 末尾「不批会怎样」五句；回复「批」或「不批」（不批请给一句理由）。
**做完看什么**：该文件 `## 状态` 从 `待批（2026-12-18）` 变成 `已批（YYYY-MM-DD）` 或 `已否（YYYY-MM-DD，理由）`。

## 2. 解锁后做三件小事（约 1–2 分钟，仍然只是这一件）

### 2.1 双击并选一个目录

**做什么**：解锁桌面，Finder 里双击 `dist/csvx.app`（等价命令：`open dist/csvx.app`）→ 看是否弹出系统选目录框 → 选一个装着 CSV 的目录（例如 `/tmp/appui`）。
**可勾选的事实**：浏览器里出现那张表（标题 `t.csv`、首行 `1 / A / 10`）。
**做完看什么**：`docs/APP_ENTRY.md:101` 第 2 步从 `partial verification` 变成 `verified（YYYY-MM-DD）`；**若没弹出，把屏幕原话贴到同一行**。

### 2.2 在 Dock 右键退出 / 按 ⌘Q

**做什么**：右键 Dock 里的 `csvx` → 退出，或按 ⌘Q；然后复制粘贴：

```bash
pgrep -fl 'csvx.app/Contents/MacOS/csvx app'
lsof -nP -iTCP -sTCP:LISTEN | grep csvx
```

**可勾选的事实**：两条命令都**不再列出**这个 `.app` 的进程或它的监听端口（退出后归零）。
**做完看什么**：`docs/APP_ENTRY.md:188` 的「Dock 右键退出 / ⌘Q」从 `不能验证` 改成 `已验证（YYYY-MM-DD）`；若进程还在，把上面的命令输出贴到同一行。

### 2.3 同时开两个窗口并数 Dock 图标

**做什么**：再开一个实例：

```bash
open -n dist/csvx.app
pgrep -fl 'csvx.app/Contents/MacOS/csvx app'
```

**可勾选的事实**：上面第二条命令列出 **2 个进程**；然后看 Dock——**1 个图标还是 2 个**。
**做完看什么**：`docs/APP_ENTRY.md:190` 的「开两个窗口/两个目录」补上「Dock 图标：1 / 2（YYYY-MM-DD）」以及第二条命令的进程数。
