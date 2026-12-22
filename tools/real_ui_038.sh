#!/bin/sh
rm -f /mnt/us/legado-kindle/src038-*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_038.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realK038.out 2>&1
echo "run_rc=$?"
echo ===FILES===
ls -l /mnt/us/legado-kindle/src038-*.pgm 2>/dev/null
echo ===TAIL===
tail -8 /mnt/us/legado-kindle/legado.log
