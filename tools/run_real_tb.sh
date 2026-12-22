#!/bin/sh
cp /mnt/us/legado-kindle/config.json /tmp/config-realTB.bak
cp /mnt/us/legado-kindle/library.json /tmp/library-realTB.bak
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
rm -f /tmp/rv*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_tb.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realTB.out 2>&1
echo run_rc=$?
ls -l /tmp/rv*.pgm 2>/dev/null
md5sum /mnt/us/legado-kindle/config.json /tmp/config-realTB.bak /mnt/us/legado-kindle/library.json /tmp/library-realTB.bak
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
