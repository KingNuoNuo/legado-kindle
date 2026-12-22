#!/bin/sh
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/legado-live.out 2>&1 </dev/null &
sleep 6
echo ===PS===
ps -ef | grep -E "legado-kindle-run|legado-worker-run|app/run.sh" | grep -v grep | head -5
echo ===LOG===
grep -a "legado-kindle started" /mnt/us/legado-kindle/legado.log | tail -2
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
lipc-set-prop com.lab126.powerd preventScreenSaver 0 2>/dev/null || true
