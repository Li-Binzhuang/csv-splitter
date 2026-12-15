# 部署 / Deploying

这个后端是**单机单用户**的：没有鉴权、默认只监听 loopback、一个进程服务一个目录。
把它当成本机或内网里的一件工具，而不是多租户服务。

## 三种安装方式

| 方式 | 命令 | 适用 |
|---|---|---|
| 发布产物 | 解压 `csvx-<平台>.tar.gz`，里面就是单个二进制 | 不想装 Rust |
| `cargo install` | `cargo install --path crates/cli` | 本机已有 Rust |
| 源码构建 | `cargo build --release -p csvx-cli` | 要改代码 |

**三种路径都有可执行的验证**，不是只写在文档里：

```bash
scripts/check_deploy_doc.sh    # 「照这份文档做一遍」：发布物名字/校验/产物内容/最小验证，红即文档过时
scripts/release-check.sh   # release 产物：解压 → 校验和比对 → demo → serve → SIGTERM
scripts/release-check.sh --target x86_64-apple-darwin   # 同一套检查，换个构建目标
scripts/install-check.sh   # 三条路径各跑一遍：源码构建 / cargo install / release 产物
```


发布产物的名字是 **`csvx-<版本>-<平台>.tar.gz`**（平台用 `uname` 的写法：
`darwin-arm64` / `linux-x86_64` / ），每个都带 `.sha256`。实测 4.2.0：

```bash
dist/csvx-4.2.0-darwin-arm64.tar.gz        22.1 MB
dist/csvx-4.2.0-darwin-arm64.tar.gz.sha256
```

（`scripts/package.sh` 另有一套**按平台**命名的本地检查产物 `csvx-macos-arm64.tar.gz`，
那是给 `install-check.sh` 用的，不是发布物；发布走 `scripts/package_release.sh`。）

解压后里头是这样：

```
csvx                 68.4 MB（DuckDB 静态链接）
web/                 前端产物（serve 会先找它，没有就退到自带 viewer）
data/                放表格的默认位置
START_CSVX.command   双击就能起（见下面「起服务」）
docs/ TRY_CSVX.sh …
```

最小验证（在干净 HOME 里实测过）：

```bash
./csvx --version                   # csvx 4.2.0 (DuckDB: compiled in)
./csvx demo -o /tmp/x
./csvx preview /tmp/x/orders.csv --rows 3
```



## 发布流程的两种验证（不需要打 tag）

`release.yml` 支持 **`workflow_dispatch` 空跑**：Actions 页面点 “Run workflow”、
`tag` 留空，四平台照样构建并上传 artifact，**只是不创建 Release**。

| 触发 | 版本号 | 构建 | 发布 |
|---|---|---|---|
| push tag `v*` | tag 本身 | ✅ | ✅ |
| `workflow_dispatch` + `tag` | 你填的 tag | ✅ | ✅ |
| `workflow_dispatch` 留空 | `dev` | ✅ | ❌（只验证流程）|

这三个分支的判定逻辑在 `scripts/release-decision.sh` 里，带自测：

```bash
$ scripts/release-decision.sh --self-test
  ok   tag push releases
  ok   dispatch without a tag dry-runs
  ok   a branch push is refused
  ok   a mismatched tag is refused
== release decision: all cases pass ==
```

**tag 与 `Cargo.toml` 版本不一致会直接失败**——否则打错了 tag 会发布一个 `--version` 说谎的二进制。
CI 每次 push 都跑这个自测。

所以正确的顺序是：

1. Actions 里空跑一次 → 四个平台的构建和打包都通过
2. 再打 `git tag v3.31.0 && git push --tags` → 真正发布

## 验证发布产物（不进网络也能验）

仓库里有两个脚本，让「用户拿到的东西」在本地就能验一遍：

```bash
scripts/package.sh --build csvx-linux-x86_64   # 打包 + sha256，产物在 dist/
scripts/release-check.sh                                # 打包后解压，跑三条最小验证
```

`release-check.sh` 做的事和用户完全一样：解压 → `--version` → `demo` → `serve` →
`/health`、`/spec`、`/rows` → `SIGTERM` 停机。发布流程调用的是**同一个**
`scripts/package.sh`，所以本地验过的打包步骤就是 tag 时跑的步骤。

`install-check.sh` 的输出（4.2.0，macOS arm64，实测）：

```
== source build ==
  ok   source         csvx 4.2.0
  ok   source         demo + serve --check
== cargo install --path ==
  ok   cargo-install  csvx 4.2.0
  ok   cargo-install  demo + serve --check
== release artifact ==
    ok   checksum matches
    ok   version matches Cargo.toml (4.2.0)
    ok   /serves the built frontend
== install check passed (3 paths) ==
```

本机实测（3.30.0，macOS arm64）：

| 项 | 值（4.2.0，macOS arm64）|
|---|---|
| 二进制 | **68.4 MB**（DuckDB 静态链接）|
| `tar.gz` | **22.1 MB** |
| 校验和 | `dist/csvx-4.2.0-darwin-arm64.tar.gz.sha256` |

## 起服务

**双击就能起（不需要终端）**：包里有 `START_CSVX.command`，双击等于

```bash
./START_CSVX.command          # 数据放 ./data，起在 8787 并自动开浏览器
```

- 目录里没有表格时它**会说**「把 CSV 放进 data 再双击」，不会静默退出；
- **已经在跑**时它不重复启动，只把浏览器带过去（`已经有一个在跑：http://127.0.0.1:8787/`）；
- **关掉那个终端窗口 = 停服务**：`serve` 把 SIGHUP 当 SIGTERM 处理（12-14 实测：修前关窗口后进程仍在监听 8787）。

命令行起法（systemd / 服务器照这个）：

```bash
csvx serve --root /srv/csvx --port 8787
# "csvx API on http://127.0.0.1:8787  (root: /srv/csvx)"
```

| 参数 | 默认 | 说明 |
|---|---|---|
| `--root` | 当前目录 | 只服务这个目录下的文件；越界与符号链接一律拒 |
| `--port` | 8787 | 绑到 `127.0.0.1:<port>` |
| `--addr` | — | 完整绑定地址；`127.0.0.1:0` 让内核挑端口 |
| `--check` | — | **只做自检然后退出**：根目录可读、端口可绑、版本打印；失败退出码 1 |

| 环境变量 | 默认 | 说明 |
|---|---|---|
| `CSVX_QUERY_TIMEOUT_MS` | 30000 | 单条 SQL / 过滤查询的时间预算；`/capabilities` 会发布生效值 |
| `CSVX_SCAN_THREADS` | 每核一段，封顶 8 | `filter` / `search` 的分段并行线程数；设 1 退回顺序扫描 |

部署前先自检（systemd 的 `ExecStartPre` 就是这么用的）：

```bash
$ csvx serve --check --root /srv/csvx --port 8787
  ok     version                4.2.0 (linux)
  ok     root                   /srv/csvx
  ok     root readable          the directory lists
  ok     bind                   127.0.0.1:8787
== configuration ok ==
$ echo $?
0
```

根目录不存在或端口被占时退出码是 1，并明确指出哪一项失败。

失败的样子（同样可以拿来对照）：

```bash
$ csvx serve --check --root /nope
  ok     version                4.2.0 (linux)
  FAIL   root                   /nope is not a readable directory
  FAIL   root readable          permission denied
  ok     bind                   127.0.0.1:8787
== 2 check(s) failed ==
$ echo $?
1
```


启动后的三个探针：

```bash
curl -s 127.0.0.1:8787/health   # {"ok":true,"ready":true,...}  ← ready 才接流量
curl -s 127.0.0.1:8787/spec     # 契约
curl -s 127.0.0.1:8787/metrics  # p50/p95、错误分布、任务
```

## systemd

仓库里有 [`deploy/csvx.service`](../deploy/csvx.service)：

```bash
sudo cp deploy/csvx.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now csvx
journalctl -u csvx -f
```

- `SIGTERM` 是优雅停机：不再接新连接、在途请求收尾、在跑的 job 最多再等 5 秒，退出码 0
- `Ready` 的判断看 `/health` 的 `ready`，不是 `ok`


## 出问题的时候 / when it will not start

| 症状 | 原因 | 处理 |
|---|---|---|
| `systemctl start` 立刻失败 | `ExecStartPre` 的 `serve --check` 退出非 0 | `journalctl -u csvx -n 20`，看是哪一项 FAIL |
| `FAIL root` | `--root` 指向的目录不存在或不可读 | 修路径或用有权限的用户 |
| `FAIL bind: Address already in use` | 端口被占 | 换 `--port`，或先 `ss -lntp | grep 8787` |
| 起来了但 `/health` 的 `ready:false` | 根目录在运行中被删/权限变了 | 修好目录即可，无需重启（探针每次现查）|
| 前端请求 400 `path is outside the served directory` | 用了绝对路径或 `../` | 传**相对**路径，见 `INTEGRATION.md` |
| 大文件过滤首屏 1.4 s 左右 | 没建列式缓存（冷档）| `POST /parquet` 或 `cache --build`，见 `/sheet` 的 `cost.tier` |
| 请求 504 | 查询超过 `CSVX_QUERY_TIMEOUT_MS` | 收窄条件，或调大预算后重启 |

错误响应永远是三字段（`error` / `parameter` / `hint`），`parameter` 指明该改哪个参数——
`API.md` 的状态码契约就是按这个排障的。

## 磁盘上会出现什么

| 文件 | 谁写的 | 删掉的后果 |
|---|---|---|
| `<file>.csv`（你的数据） | **没人写**，只读 | — |
| `<file>.journal` | 编辑操作（append-only） | **编辑的唯一存放地**（12-15 实测：删掉后同一格从 999 变回 20），删了等于丢改动，别删 |
| `<file>.idx` | 行索引，自动生成 | 删除只损失一次重建（2.5 GB 约 0.3 s） |
| `<file>.parquet` | 列式缓存（`POST /parquet` 或 `cache --build`） | 删除只损失构建时间（2.5 GB 约 11 s / 427 MB） |

升级与回滚：**换二进制即可**。数据在 CSV 与 `.journal` 里，sidecar 可随时重建；
回滚就是换回旧二进制，不需要迁移。

## 观测

- `/metrics` 的 `routes.*.maxMs` 找慢端点，`slowRequests` 是 ≥1 s 的计数
- 每个响应带 `X-Response-Time`，前端也能读
- `jobs.running` 是「现在能不能安全停机」的依据

## 安全清单

| 项 | 状态 |
|---|---|
| 默认只监听 loopback | ✅ 绑非 loopback 时启动会打 warning |
| 路径越界 / 符号链接 | ✅ 400，有测试 |
| 请求上限（查询串 16 KB / 行 24 KB / 头 64 行） | ✅ |
| 慢客户端 | ✅ 读 10 s / 写 30 s 超时 |
| 鉴权 | ❌ **没有**。要跨机器访问，请放在带鉴权的反向代理后面 |
| 多用户隔离 | ❌ **没有**。一个进程一个目录，编辑是单用户语义 |

## 平台差异

| 平台 | 差异 |
|---|---|
| Linux / macOS | `SIGTERM`/`SIGINT` 走优雅停机 |
| Windows | 没有可捕获的 SIGTERM；`Ctrl+C` 直接结束进程。CLI 与后端功能一致 |

想在非 Windows 机器上验证 Windows 能否编译：

```bash
brew install mingw-w64
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc \
CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++ \
  cargo build --release --target x86_64-pc-windows-gnu -p csvx-cli
```

这证明**能编译**（`.exe` 会产出），但不证明**能运行**——运行证据在 Windows 机器上，
由 `windows-check` 或 release matrix 提供。

CI 里只有一个 Windows 通道：`.github/workflows/windows.yml`，在 **windows-latest 上用
MSVC** 跑 `cargo check -p csvx-cli`，只在 `crates/**` 或依赖清单变化时触发。

曾经用 ubuntu + mingw-w64 做这件事，**失败了**，原因值得记下来：那个 mingw 是 GCC 10 的
win32 线程模型，它的 libstdc++ **没有 `std::mutex` / `std::shared_mutex`**，而 DuckDB 的头
文件用到了两者，于是死在 `libduckdb-sys` 里。一个连引擎都编译不了的交叉检查，不算交叉检查。

## 安装自检、升级与回滚（离线）

### 安装自检

安装后用 `scripts/install_selfcheck.sh` 检查 prefix；前缀可用环境变量
`CSVX_INSTALL_PREFIX` 指定，或由脚本参数给出。输出一个 JSON 对象，包含：

- `install-manifest.json` 是否存在；若安装时提供了 release manifest，
  prefix 内还会保留 `release-manifest.json`，自检会比对它的 sha256；
- `bin/csvx` 是否可执行、版本是否与 manifest 一致；
- 当前平台是否与 manifest 的 platform 一致；
- `share/csvx/docs` 下 SECURITY/MIGRATION 是否存在；
- 审计目录是否可写（默认 `PREFIX/var/csvx/audit`）。

任一项失败时 JSON 的 `ok=false` 并以非零退出；脚本不访问网络。

### 升级

1. 用新版本离线包和对应 release manifest；
2. 先安装到新的 prefix，或保留旧 prefix 备份；
3. 运行自检；
4. 切换 PATH/服务 unit 到新 prefix；
5. 保留旧 prefix 直到试点验证通过。

### 回滚

1. 停止服务；
2. 将 PATH/unit 指回旧 prefix；
3. 运行旧 prefix 的自检；
4. 确认审计与 journal 仍在预期位置。

### 升级/回滚演练

仓库内脚本 `scripts/test_upgrade_rollback.sh` 会用两个本地 prefix 模拟旧/新版本：

1. 两边分别自检；
2. 把 `current` 指向新版并自检；
3. 回滚 `current` 到旧版并自检；
4. 删除旧 prefix 后确认自检拒绝。

它不下载、不联网，输出一行结果；用于发布前验证切换路径。

### 排障顺序

1. `install-manifest.json` 是否存在且可解析；
2. 二进制是否可执行、`--version` 是否可读；
3. manifest 的 platform 是否与当前主机一致；
4. docs 是否完整；
5. 审计目录权限；
6. 最后才检查业务命令与数据权限。
