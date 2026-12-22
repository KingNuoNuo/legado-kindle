#!/bin/sh
rm -f /tmp/legado-live.out
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/legado-live.out 2>&1 </dev/null &
sleep 6
echo "---PS---"; ps -ef | grep -E "legado-kindle-run|legado-worker-run|packages/legado-kindle/app/run" | grep -v grep | head -8
echo "---LOG---"; tail -20 /mnt/us/legado-kindle/legado.log 2>/dev/null | cut -c1-220
echo "---OUT---"; tail -5 /tmp/legado-live.out 2>/dev/null
lipc-set-prop com.lab126.powerd preventScreenSaver 0 2>/dev/null || true
echo "---PORT---"; netstat -ltn 2>/dev/null | grep 1122 | head -3 || true
