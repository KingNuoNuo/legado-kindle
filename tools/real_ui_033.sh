#!/bin/sh
rm -f /mnt/us/legado-kindle/k*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/scriptK.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realK.out 2>&1
echo "run_rc=$?"
echo ===CFG===
cat /mnt/us/legado-kindle/config.json
echo
echo ===LOG===
grep -a -E "timing|fb update|started" /mnt/us/legado-kindle/legado.log | tail -12
echo ===ERR===
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -4
ls -l /mnt/us/legado-kindle/k*.pgm
