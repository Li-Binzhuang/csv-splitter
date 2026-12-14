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

## 还缺的（下一步）

1. **一条脚本**：`scripts/check_handover.sh` —— 解包到临时 HOME、起服务、请求 `/` 与 `/rows`、断言 meta 与首行，**失败即红**。
2. **打包即校验**：`package_release.sh` 开头调用 `check_build_freshness.py target/release/csvx`，旧了直接拒打包。
