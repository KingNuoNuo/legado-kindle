#!/bin/sh
if [ -f /tmp/legado-kindle-run.pid ]; then
  pid=$(cat /tmp/legado-kindle-run.pid 2>/dev/null)
  if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
    echo "运行中"
    exit 0
  fi
fi
if ps | grep -q "[l]egado-kindle-r" || ps | grep -q "[y]uedu-eink-run"; then
  echo "运行中"
  exit 0
fi
echo "未运行"
