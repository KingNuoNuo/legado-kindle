#!/bin/sh
cp /mnt/us/legado-kindle/config.json /tmp/layout-config.bak 2>/dev/null || true
rm -f /mnt/us/legado-kindle/lt*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_layout.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realLT.out 2>&1
echo "run_rc=$?"
echo ===FILES===
ls -l /mnt/us/legado-kindle/lt*.pgm 2>/dev/null
echo ===LOG===
grep -a -E "timing|fb update" /mnt/us/legado-kindle/legado.log | tail -10
echo ===ERR===
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -4
echo ===CFG===
cat /mnt/us/legado-kindle/config.json
