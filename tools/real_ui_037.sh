#!/bin/sh
rm -f /mnt/us/legado-kindle/ime037-*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_037.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realK037.out 2>&1
echo "run_rc=$?"
echo ===TAIL===
tail -20 /mnt/us/legado-kindle/legado.log
echo ===FILES===
ls -l /mnt/us/legado-kindle/ime037-*.pgm 2>/dev/null
