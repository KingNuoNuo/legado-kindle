#!/bin/sh
cd /mnt/us/y027 || exit 1
pkill -9 legado-kindle 2>/dev/null
LEGADO_WEB_PORT=1122 ./legado-kindle --data /mnt/us/y027/data > normal.log 2>&1 &
sleep 4
printf '%s' '{"name":"主循环测试","pattern":"a","replacement":"b","isRegex":false,"isEnabled":true,"order":2,"group":""}' > /tmp/r2.json
curl -s -H 'Content-Type: text/plain' --data-binary @/tmp/r2.json http://127.0.0.1:1122/saveReplaceRule; echo
sleep 2
grep -a 'web change redraw' normal.log || echo NO_REDRAW
tail -6 normal.log
pkill -9 legado-kindle 2>/dev/null
