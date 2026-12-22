#!/bin/sh
# KUAL 启动入口：先让 KUAL 返回，再交给主启动脚本或 KPM 启动
BASE=${LEGADO_BASE:-/mnt/us/legado-kindle}
if [ -f "$BASE/run.sh" ]; then
  ( sleep 1; sh "$BASE/run.sh" ) >/dev/null 2>&1 &
elif [ -x /var/local/kmc/bin/kpm ]; then
  ( sleep 1; /var/local/kmc/bin/kpm launch legado-kindle ) >/dev/null 2>&1 &
elif command -v kpm >/dev/null 2>&1; then
  ( sleep 1; kpm launch legado-kindle ) >/dev/null 2>&1 &
else
  echo "未找到 $BASE/run.sh，也未找到 KPM"
  exit 1
fi
exit 0
