#!/bin/sh
# KPM 启动钩子：立即后台启动，减少书库停留在脚本原文页的时间
PKG_DIR=$(cd "$(dirname "$0")" && pwd)
if command -v nohup >/dev/null 2>&1; then
  nohup sh -c "exec sh '$PKG_DIR/app/run.sh'" >/dev/null 2>&1 &
else
  ( exec sh "$PKG_DIR/app/run.sh" ) >/dev/null 2>&1 &
fi
exit 0
