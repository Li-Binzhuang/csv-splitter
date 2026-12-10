# 首次使用审计（2026-12-10）

**判据**（PM 2026-12-10 巡检）：从打开页面到看见第一行数据 ≤3 次点击、≤2 秒、不需要读任何文档。

## 结论

| 指标 | 修前 | 修后 | 判据 |
|---|---|---|---|
| 点击数 | **无法完成**（空文件夹是死路，只能自己去磁盘上找 CSV） | **1** | ≤3 ✅ |
| 点击到首行 | — | **105 ms** | ≤2 s ✅ |
| 空态出现到可点 | — | **118 ms** | — |
| 需要读文档 | 需要（得知道 `⚙` 里有「选择文件夹」） | **不需要** | ✅ |

## 修前：一个死路

空文件夹只显示一句话和「选择文件夹…」按钮：

> 这个文件夹里没有 csv / tsv 文件。换一个目录，或把表格放进来再刷新。　[选择文件夹…]

**它告诉你去哪，却没给你东西可看**——全新用户必须先在自己机器上找到（或造出）一个 CSV，
才能看到这个产品长什么样。而 `csvx demo` 早就有现成的示例数据，只是没接到界面上。

## 修后：一次点击

空态改成：

> 这个文件夹里还没有表格。先看一个示例，或换成你自己的文件夹。　[**先看一个示例**]

点击走 `POST /demo`：服务端用**和 `csvx demo` 同一个生成器**写出 `orders.csv`（20,120 行），
前端刷新文件列表并打开它。**1 次点击、105 ms 后第一行数据在屏幕上**，并直接给出三件事可做：

```
这张表已经打开，先试一件事：
  看看某一列有哪些取值 · 统计某一列 · 先导一小段看看 · 不用了
```

## 实测方式（可复现）

headless Chrome（`:9333`）+ 空目录 serve（`--root <空目录>`）+ 静态站（`frontend/dist`）：

1. 清 `localStorage`，只写 `csvx.apiBase`；
2. 打开页面，**等到「先看一个示例」按钮出现**（118 ms）；
3. 点它，轮询 `.grid tbody tr` 直到出现数据行（**105 ms**，首行 `20 · C042989 · Puebla · 2639.00 · 2026-08-15`）。

## 第一屏真正的样子：连不上服务（本轮已修）

新用户 100% 先遇到这个，而不是空文件夹。修前只有一句「连不上本地服务 · 先运行 csvx serve，再刷新这一页」——
**命令在另一行里，得从页面上抄到终端**。修后首屏直接给出：

```
服务还没起来。复制这一行到终端跑，然后回来点「重试」：
csvx serve --root . --addr 127.0.0.1:8899   [复制命令] [重试]
--root .：把当前目录当作要展示的文件夹，表格放在这里
--addr 127.0.0.1:8899：页面正在这个地址上找服务
看到「csvx API on http://127.0.0.1:8899」就说明起来了，回来点「重试」即可。
```

- **地址取自页面正在用的 `apiBase`**：指着默认端口 8765 却让页面等 8899，是「照做了还是不行」的开始；
- 地址写坏时回落到文档默认值（127.0.0.1:8765），并有单测覆盖；
- 真机（headless，服务未启动）实测：**命令、两个按钮、两条参数解释都在屏上**，且不再同时显示原始英文报错。

## 首屏那三个按钮，逐个点过

示例打开后出现「这张表已经打开，先试一件事」，三个按钮**必须真的做事**——点下去什么都不发生，比没有按钮更糟。

| 按钮 | 修前 | 修后 |
|---|---|---|
| 看看某一列有哪些取值 | ✅ 打开筛选行、列出该列最常见取值 | 不变 |
| **统计某一列** | ❌ **静默无操作** | ✅ 打开右侧「统计面板」（列概况 / 空值 / 重复 / 类型分布）|
| 先导一小段看看 | ✅ 导出前 1,000 行并给提示 | 不变 |

**根因**：`panel:*` 类命令由**外壳**（App）处理，而按钮只查了 `commands.current`（表格组件自己的注册表）——
查不到，就什么都不做，也不报错。现在 `panel:` 前缀的步骤走外壳，并新增守卫：
**每个 first-run 步骤要么由外壳处理，要么存在于某个菜单里**。

## 「命令敲完，界面自己出现」（本轮已修）

修前：`csvx serve` 只打印一行 `csvx API on http://127.0.0.1:8787  (root: …)`，然后**什么都不发生**——
用户得知道这行是地址、还得自己开浏览器。前两笔修好的「连不上服务给命令」「空文件夹给示例」**都假设用户已经在看那个页面了**，
中间这一步恰是最容易断的。

修后：

| 场景 | 行为 |
|---|---|
| 人在终端里敲 `csvx serve` | 监听成功后**自动打开浏览器**到 `http://<实际绑定的地址>/`（默认开） |
| 输出被管道接走（脚本、测试、supervisor） | **不打开**——stdout 不是终端就不该弹窗 |
| `CI=1` 或 `SSH_TTY` 或 Linux 无 `DISPLAY` | **不打开**，改印一行 `(no desktop here — open <url> yourself)` |
| 想强制 / 禁止 | `--open` / `--no-open` |

**地址取的是 `listener.local_addr()`**，不是常量——与 `751c9daa` 同一条教训。

实测：`--addr 127.0.0.1:8931 --open` → `opened http://127.0.0.1:8931/ in your browser`；
管道场景 → 只有 banner、无打开动作；`CI=1` → `(no desktop here — open … yourself)` 且**退出码 0、不卡住**。

## `--open` 打开的是哪一个界面？（本轮发现并修）

`csvx serve --open` 打开的是 `served /` —— 而 `/` 原来返回的是**内置的 13 KB 极简查看器**（`VIEWER_HTML`），
**不是** React 产品界面：本轮之前修的空态示例、首屏命令、first-run 三键，**全在 React 那一侧**。

也就是说：链路的最后一跳把用户送到**另一个产品**。

修法：新增 `--web <dir>`，把构建好的前端挂在 `/`：

| 命令 | `/` 返回 |
|---|---|
| `csvx serve --root .` | 内置极简查看器（**新装机器没有 `dist` 时仍可用**） |
| `csvx serve --root . --web frontend/dist` | **真正的产品界面**（React 构建产物）|

- 资源 `/assets/*` 从同一目录读，带正确 `Content-Type`；
- **路径越界被拒**（`/assets/../secret.txt` → 非 200），与「服务目录」同一条规则；
- 实测：`/` 返回 React 的 `index.html`；`/assets/index-f8g9qaPH.js` → **200 / text/javascript / 595,926 B**；越界 → **404**。

**默认仍是内置查看器**是有意的：新装的二进制旁边通常没有 `dist`，此时它必须还能用。

## 自动探测（本轮）

不传 `--web` 时，`csvx serve` 自己找构建产物：**二进制所在目录**（`web/`、`frontend/dist/`）→ **当前目录**（`frontend/dist/`），
**只有真的含 `index.html` 才算**。找到就用真应用，找不到就用内置查看器，并且**启动日志明说用的是哪一个**：

```
csvx API on http://127.0.0.1:8960  (root: /tmp/auto)
  app   viewer                 frontend/dist (the built frontend)
```

```
csvx API on http://127.0.0.1:8961  (root: /tmp/auto)
  app   viewer                 the built-in viewer (no frontend next to this binary; pass --web <dir> for the full app)
```

实测：在仓库目录里跑 → `/` 返回 React 的 `<title>csvx workbench</title>`；在 `/tmp` 里跑 → 内置查看器。
`--no-web` 强制内置（测试与脚本要可预测的页面，所以 `serve` 的测试 harness 全部带它）。

## 发布包里那一半（本轮补）

自动探测只在**旁边真有 `frontend/dist`** 时才生效——而 `package_release.sh` 原来**只打二进制**，
装了 release 的用户永远看不到 React 界面。现在构建产物随包走 `web/`（`csvx serve` 的第一查找位置）：

```
release web/: 3 files
```

- `frontend/dist` 没构建时**跳过并说明**（`release web/: skipped (… run npm run build …)`），二进制仍可用；
- `verify_dist.sh` 增加 `web` 检查：有 `web/` 就必须有 `index.html` 且含 `<title`——**空目录比没有更糟**，它会被发现、然后静默回落；
- 实测（模拟打包布局：二进制 + `web/` 同级、从 `/tmp` 启动）：启动日志指向 `<pkg>/web (the built frontend)`，
  `/` 返回 **`<title>csvx workbench</title>`**，`/assets/index-*.js` → **200 / 595,926 B**。
- **门禁**：`scripts/release-check.sh` 现在从**解包出来的产物**起 serve 并断言
  **`/` 的标题是 `csvx workbench`**、`index.html` 引用的**每个 `/assets/*` 都 200 且在包内**；
  `scripts/package.sh` 也随带 `web/`，让「被检查的包」和「用户下载的包」形状一致。
  两个反例都验过：换掉标题 → `FAIL: / is not the built frontend`；删掉 `index-*.js` → `FAIL: … answered 404`。
- **不启服务的一致性检查**：`scripts/check_web_assets.py` 只读两份文件——`index.html` 引用的 `/assets/*` 必须真的在包里。
  `release-check.sh` 在**解包后第一件事**就跑它：陈旧 dist（`index.html` 指向 `index-OLD.js`）或缺文件在这里就红，
  不用等用户打开页面。自测 3 条（缺 css / 齐全 / 无引用），实测缺 1 个 css → `web_assets=dirty`、退出码 1。

## 顺带修掉一个真 bug：日志写进关闭的管道会**杀死服务**

测试里，harness 只读 `csvx serve` 的**第一行**就把管道关掉 → 第二行 `println!` 触发 **EPIPE panic** → 整个服务崩掉，
连接被 reset（`Connection reset by peer`）。真实世界里，`csvx serve | head -1` 或「只读首行再关管道」的 supervisor 都会踩到。

修法：`serve` 的启动日志改走 `say()`，**写失败被忽略**——**日志永远不该是致命的**。实测 `serve | head -1` 之后
`/health` 仍返回 **200**。

**同一类问题在 CLI 里是全局的**：给 `csvx` 装了一条 EPIPE 感知的 panic hook——`csvx --help | head -5` 这类用法
原本会让进程 **panic（退出码 101，打印 `failed printing to stdout: Broken pipe`）**，读起来像 csvx 的 bug，其实是读端先走了。
现在遇到 EPIPE **安静退出 0**；其他 panic 仍走默认 hook。守卫：`a_reader_that_closes_early_does_not_panic_the_tool`。

## 端口对不上的「连不上服务」（本轮修）

`csvx serve` 默认端口是 **8787**，而这个前端 bundle 的默认 API 是 **8765**。于是：

```
敲 csvx serve --open → 浏览器打开 http://127.0.0.1:8787/
                     → 页面去连 8765 → 「连不上本地服务」
```

**服务就在那里，页面却说连不上。** 页面也不能自己从 `location` 猜地址：同一份 bundle 还会被静态站（测试）和 Vite（开发）托管，猜错两种情况。

修法：**服务它的那台服务器自己说**。`csvx serve` 在它送出的 `index.html` 的 `<head>` 里注入一行：

```html
<meta name="csvx-api" content="http://127.0.0.1:8787">
```

前端 `apiBase()` 的优先级变成：**用户设置 → 构建期变量 → 注入的 meta → 文档默认值**。

实测：`serve --web frontend/dist` 的 `/` 含 `csvx-api" content="http://127.0.0.1:8996"`；静态站（同一份 dist）**没有**这一行（0 次匹配）。
单测 3 条覆盖优先级（注入 > 默认、用户选择 > 注入、无注入 → 8765）。

## 仍缺什么（记录）

- **服务起来了但目录是空的**：现在是「先看一个示例」（1 次点击 / 105 ms 见首行）——已修。
- **示例落点**：示例写在当前服务目录，空态文案已补一句「会在当前文件夹里生成 orders.csv，不覆盖已有文件」。
