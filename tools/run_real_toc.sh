#!/bin/sh
cp /mnt/us/legado-kindle/config.json /tmp/config-realtoc.bak
cp /mnt/us/legado-kindle/library.json /tmp/library-realtoc.bak
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
rm -f /mnt/us/legado-kindle/rt*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_toc.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realtoc.out 2>&1
echo run_rc=$?
ls -l /mnt/us/legado-kindle/rt*.pgm 2>/dev/null
md5sum /mnt/us/legado-kindle/config.json /tmp/config-realtoc.bak /mnt/us/legado-kindle/library.json /tmp/library-realtoc.bak
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
