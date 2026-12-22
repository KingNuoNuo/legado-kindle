#!/bin/sh
# Name: 阅读EINK
# Author: legado-kindle
# Icon: /mnt/us/legado-kindle/assets/icon.png
# 直接运行已复制到 /mnt/us/legado-kindle 的原生程序（不依赖 KPM / KUAL）
if [ -f /mnt/us/legado-kindle/bin/run.sh ]; then
  exec sh /mnt/us/legado-kindle/bin/run.sh
fi
