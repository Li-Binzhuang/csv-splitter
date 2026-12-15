# 把它交给别人：从拿到 tarball 到看见第一行数据

目标读者：**没装 Rust、没装 Node** 的同事。给他一个 23 MB 的 tarball，五条命令内看到数据。

## 五条命令（macOS arm64）

```bash
curl -LO <发布地址>/csvx-4.2.0-darwin-arm64.tar.gz       # 1. 拿到包
shasum -a 256 -c <(echo "<sha256>  csvx-4.2.0-darwin-arm64.tar.gz")   # 2. 校验（可选但建议）
tar -xzf csvx-4.2.0-darwin-arm64.tar.gz                  # 3. 解压
cd csvx-4.2.0-darwin-arm64 && ./csvx serve --root ./data # 4. 起服务（会自动打开浏览器）
open http://127.0.0.1:8787/                              # 5. 已经在浏览器里了，这步可以省
```

`./data` 里放 CSV 即可；`serve` 会读当前目录下第一张表并渲染。

## 从 tarball 到第一行数据：实测总耗时（2026-12-15）

干净 HOME（`/tmp/t2row/home`），**从 tarball 已经在手**开始计时：

| 步骤 | 耗时 |
|---|---:|
| 校验 `shasum -a 256 -c …` | **< 0.1 s** |
| 解压 `tar -xzf` | **0.14 s** |
| `./csvx serve --root ./data` → `/health` 就绪 | **37 ms** |
| 浏览器打开 → **第一行渲染出来** | **256 ms** |

**合计约 0.45 s**（不含下载与人工敲命令）。第一行实测是 `1 O0001 C0001 10 ok`。

> 注意：校验那一步**曾经必失败**——`.sha256` 里写的是 `dist/csvx-…tar.gz`，把包拷到别处后
> `shasum -c` 报 `FAILED open or read`（字节明明一样）。现在校验文件写**裸文件名**，
> 拷到任何地方都能直接 `-c`（实测 `csvx-4.2.0-darwin-arm64.tar.gz: OK`）。

## 干净环境真跑一次（2026-12-14）

```bash
HOME=/tmp/cleanhome ./csvx serve --root /tmp/cleanrun/data --addr 127.0.0.1:18081
```

- **HOME 是空的临时目录**，没有任何既有配置
- 页面 `title` = `csvx workbench`，自动打开 `orders.csv`
- **第一行数据渲染出来**：`1 O0001 C0002 10 ok`（28 行视口）
- 静态资源 `/assets/index-*.js`、`/assets/index-*.css` 均 200

## 这一轮踩到的真问题（已修）

**发布包里的二进制是旧的** → 页面打开后显示「服务还没起来」。

原因：`scripts/package_release.sh` 只在**二进制不存在**时才编译（`if [[ ! -x "$BIN" ]]`），
而 `target/release/csvx` 早就在那，于是 12-10 的老二进制被重新打包进 12-14 的 tarball。
老二进制**不会给 `index.html` 注入 `<meta name="csvx-api">`**，页面于是按默认地址 `127.0.0.1:8765` 找服务——
服务明明在 18081 上跑着，用户看到的却是「服务还没起来」。

修复：重新 `cargo build --release` 后再打包；现在页面带

```
<meta name="csvx-api" content="http://127.0.0.1:18081">
```

**这个坑的教训**：打包脚本「有就不编」在发布链路里等于**发旧货**。
`scripts/check_build_freshness.py` 已经能判断二进制是否比源码旧——打包前应当先跑它，而不是相信文件存在。

## 已经收严的两层（都在 `scripts/release-check.sh`）

| 层 | 检查 | 不通过会怎样 |
|---|---|---|
| 1 | **不打包旧二进制**：`package_release.sh` 先跑 `check_build_freshness.py`，旧了重编 | 旧货根本不会进 tarball |
| 2 | **打进去的能自证身份**：tarball 里 `./csvx --version` 的版本必须等于 `Cargo.toml` | `FAIL: shipped 4.1.0, Cargo.toml says 4.2.0 — 打包了旧货` |

第二层是必要的：**旧二进制同样能打印 `--version`**，只看「能不能跑」查不出它是旧货。

另外 `release-check.sh` 现在把 `serve` 放在**临时 HOME**（`$WORK/home`）里跑——干净环境是默认，不是可选项。

实测（2026-12-14）：

```
ok   version matches Cargo.toml (4.2.0)
ok   /health ready
ok   /rows answered with keys
ok   / serves the built frontend
ok   2 referenced asset(s) present and served
ok   SIGTERM shutdown
== release check passed: csvx-macos-arm64.tar.gz ==
```

## 还缺的（下一步）

`scripts/check_handover.sh`：解包 → 起服务 → **断言 `index.html` 带 `csvx-api` meta、`/rows` 有首行**，失败即红。
（`release-check.sh` 已经覆盖了大部分，但它是「开发机上的自检」，还没有一个**只依赖 tarball** 的独立检查。）
