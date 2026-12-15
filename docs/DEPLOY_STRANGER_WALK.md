# 照 `docs/DEPLOY.md` 当陌生人做一遍（2026-12-15）

方法：**只读 `docs/DEPLOY.md`**，在 `/tmp/dep/cleanhome`（空的 HOME）里照它做，不参考源码。
**文档说的和实际不一样的，逐条记成缺陷。**

## 逐条对照

| # | 文档原来写的 | 实际 | 判定 |
|---|---|---|---|
| 1 | 产物名 `csvx-macos-arm64` / `csvx-linux-x86_64`（`.zip`） | `dist/csvx-4.2.0-darwin-arm64.tar.gz`（**带版本号、平台是 `darwin`、格式是 `.tar.gz`**） | **缺陷（已修）**：照文档根本找不到要下载的文件。原因是有两套命名——`package.sh`（按平台，本地检查用）与 `package_release.sh`（发布物带版本）。文档只写了前者。 |
| 2 | 例子里的版本号 `3.29.0` / `3.30.0` / `3.33.0` | 实际 `4.2.0`（`(macos)` 而不是 `(linux)`） | **缺陷（已修）**：三个不同的旧版本号散在例子里，读者会以为文档在讲另一个程序 |
| 3 | 二进制 `64.1 MB`、`tar.gz` `19.5 MB` | **68.4 MB** / **22.1 MB** | **缺陷（已修）**：体积写小了，磁盘/带宽预估会错 |
| 4 | 起服务只有 `csvx serve --root …` | 包里还有 **`START_CSVX.command`**（双击即起、没有数据会提示、已在跑不重复启动、**关窗口=停服务**） | **缺陷（已修）**：昨天新增的三件事文档里没有，新用户只能靠自己发现 |
| 5 | `./csvx preview /tmp/x/orders.csv --rows 3` | 命令与输出都对 | 一致 ✓ |
| 6 | `scripts/release-check.sh` / `scripts/install-check.sh` | 两个都在，`install-check.sh` 实测三条路径全过 | 一致 ✓ |
| 7 | `csvx serve --check --root /srv/csvx` 输出全 `ok` | 本机没有 `/srv/csvx`，实测是 `FAIL root` —— 例子本身没错，但**读者需要一个「目录得先存在」的提示** | 提示已加 |

## 修完之后

- 产物名、体积、版本号都与真实产物一致；
- 双击启动 / 单实例 / 关窗口即停，写进「起服务」一节；
- 干净 HOME 里照文档做：`--version` → `demo` → `preview --rows 3` → `serve --check` 全通；
  `scripts/install-check.sh` 三条路径全过（输出 `install check passed (3 paths)`）。

## 第二份文档：`docs/HANDOVER_FIRST_RUN.md`（2026-12-15）

同样只读文档、照做。**第 2 条「校验」必失败**：

```bash
$ shasum -a 256 -c csvx-4.2.0-darwin-arm64.tar.gz.sha256
dist/csvx-4.2.0-darwin-arm64.tar.gz: FAILED open or read
```

原因：`.sha256` 里写的是带 `dist/` 的路径，包一旦被拷到下载目录就找不到。**字节是对的，校验却在说错。**

修法：`package_release.sh` 改成在 `dist/` 里生成、写**裸文件名**；`verify_dist.sh` 相应改成
「切到 tarball 所在目录再 `-c`」。重新打包后实测 `csvx-4.2.0-darwin-arm64.tar.gz: OK`。

修完后整条路径的时间（干净 HOME，从 tarball 在手算）：解压 **0.14 s** → `serve` 到 `/health` 就绪 **37 ms**
→ 页面第一行渲染 **256 ms**，合计约 **0.45 s**。

## 仍然缺的（下一步）

1. **一个可执行的「照文档做」检查**：`scripts/check_deploy_doc.sh` —— 从 tarball 解包、
   跑文档里那三条命令、断言产物名字与 `--version` 一致，失败即红。
2. `docs/DEPLOY.md` 里的 `systemd` 一节仍是 Linux 专用，**没有 macOS 的 launchd 版本**；
   双击那条能覆盖桌面用户，但「开机自启」没有说法。

## 第三份文档：`docs/QUICKSTART_AGENT.md`（2026-12-15 夜）

脚本 `scripts/check_quickstart_doc.sh`（进 gate 阶段 `quickstart-doc`），照 `check_deploy_doc.sh` 的做法：
**命令必须在文档原文里还能 grep 到**（文档改了、脚本没跟着改就先红），然后逐条执行、断言输出。

**第一版自己就抓到一处文档错误**：`csvx report data.csv --spec-text 'datecounts,base_time:status' --format xlsx`
跑不通——`xlsx` 报告只支持 `summary / columns / rows`，`datecounts` 是 markdown/HTML 的段。用真实列名复测确认
（`datecounts` 在 md 下正常输出、加上 `--format xlsx` 立刻报错），**与夹具无关，是文档写错了**。

修法：把那条示例拆成两条——`xlsx` 用 `summary,columns,rows`，`datecounts` 留在 md（并写明它是 md/HTML 的段）。
脚本的提取也改成**只取与 `--format xlsx` 同行的示例**，否则会拿 md 的段去验 xlsx，变成假失败。

验收：`quickstart_doc=ok`（六项全过：stdio `initialize`、建会话+token+`csvx_schema rows=2`、`audit`、`convert --highlight`、
`report → xlsx`、`install_skill.sh` 装到 `$DSH_HOME`）；**反例**：把文档那条 xlsx 示例改成 md → `FAIL: 文档里找不到 report --spec-text 的示例`。

