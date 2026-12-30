#!/bin/sh
# KUAL 启动入口：先让 KUAL 返回，再交给主启动脚本或 KPM 启动
BASE=${LEGADO_BASE:-/mnt/us/legado-kindle}
RUN_SH=
if [ -f "$BASE/bin/run.sh" ]; then
  RUN_SH="$BASE/bin/run.sh"
elif [ -f "$BASE/run.sh" ]; then
  RUN_SH="$BASE/run.sh"
fi
if [ -n "$RUN_SH" ]; then
  (
    sleep 1
    exec sh "$RUN_SH"
  ) >/dev/null 2>&1 &
  exit 0
fi
if [ -x /var/local/kmc/bin/kpm ]; then
  ( sleep 1; /var/local/kmc/bin/kpm launch legado-kindle ) >/dev/null 2>&1 &
  exit 0
fi
if command -v kpm >/dev/null 2>&1; then
  ( sleep 1; kpm launch legado-kindle ) >/dev/null 2>&1 &
  exit 0
fi
# 都找不到时给出可诊断的提示（eips 不支持中文，必须写 ASCII）
echo "legado-kindle: run.sh not found under $BASE" >&2
if command -v eips >/dev/null 2>&1; then
  eips "legado-kindle: run.sh not found" >/dev/null 2>&1 || true
fi
exit 1
