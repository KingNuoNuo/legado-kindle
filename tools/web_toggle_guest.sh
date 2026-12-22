#!/bin/sh
cd /mnt/us/y028 || exit 1
pkill -9 legado-kindle 2>/dev/null
printf 'wait 800\ntap 1150 62\nwait 500\ntap 900 350\nwait 4000\ntap 900 350\nwait 4000\n' > toggle_script.txt
LEGADO_WEB_PORT=1122 ./legado-kindle --data /mnt/us/y028/data --script toggle_script.txt > toggle.log 2>&1 &
sleep 3
curl -s -m 2 -o /dev/null -w 'after_off_http=%{http_code}\n' http://127.0.0.1:1122/ || echo 'after_off_http=fail'
netstat -ltn 2>/dev/null | grep 1122 || echo 'port_off=closed'
sleep 4
curl -s -m 2 -o /dev/null -w 'after_on_http=%{http_code}\n' http://127.0.0.1:1122/ || echo 'after_on_http=fail'
netstat -ltn 2>/dev/null | grep 1122 || echo 'port_on=closed'
wait
echo ---log---
grep -a -E 'web:|script tap|Timing|panic' toggle.log | tail -20
