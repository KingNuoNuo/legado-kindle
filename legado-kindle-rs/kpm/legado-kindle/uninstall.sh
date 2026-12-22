#!/bin/sh
# KPM 卸载钩子：不删除包文件（由 KPM 处理），保留用户阅读数据
if [ "$1" = "upgrade" ]; then
  exit 0
fi
rm -f /mnt/us/documents/legado-kindle.sh
echo "legado-kindle 已卸载；书架与设置仍保留在 /mnt/us/legado-kindle"
exit 0
