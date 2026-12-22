#!/bin/sh
rm -f /mnt/us/legado-kindle/ime036-*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_036.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realK036.out 2>&1
echo "run_rc=$?"
echo ===SHORTLOG===
grep -a -E "script |timing |boot:|panic|error" /mnt/us/legado-kindle/legado.log | tail -80
echo ===FILES===
ls -l /mnt/us/legado-kindle/ime036-*.pgm 2>/dev/null
