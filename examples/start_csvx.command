#!/usr/bin/env bash
# 双击就能起：把当前目录当数据目录，起服务并打开浏览器。
# 给没有终端的同事：macOS 上 .command 双击即在终端里执行；Windows 用 start_csvx.bat。
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
cd "$HERE"
ROOT=${1:-$HERE/data}
if [[ ! -d "$ROOT" ]]; then
  echo "把要看的 CSV 放进 $HERE/data 再双击这个文件（现在它还不存在）。"
  echo "也可以把目录拖到这个文件上：start_csvx.command ~/我的表格"
  read -r -p "按回车关闭…" || true
  exit 1
fi
echo "数据目录：$ROOT"
echo "服务起来后浏览器会自动打开；关掉这个窗口就停。"
exec ./csvx serve --root "$ROOT"
