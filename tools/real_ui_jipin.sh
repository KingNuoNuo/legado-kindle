#!/bin/sh
rm -f /mnt/us/legado-kindle/jr*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/scriptJR.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realJR.out 2>&1
echo "run_rc=$?"
echo ===TIMING===
grep -a "timing" /mnt/us/legado-kindle/legado.log | tail -10
echo ===START===
grep -a "started" /mnt/us/legado-kindle/legado.log | tail -3
echo ===ERR===
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -4
ls -l /mnt/us/legado-kindle/jr*.pgm 2>/dev/null
