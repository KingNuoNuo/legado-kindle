#!/bin/sh
if ps | grep -q "[y]uedu-eink-run"; then
  echo "运行中"
else
  echo "未运行"
fi
