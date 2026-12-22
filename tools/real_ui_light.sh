#!/bin/sh
rm -f /mnt/us/legado-kindle/l*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/scriptL.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realL.out 2>&1
echo "run_rc=$?"
echo "flAfterScript=$(lipc-get-prop com.lab126.powerd flIntensity)"
echo ===CFG===
grep -E "brightness|brightness_max|dither_v2|grayscale_256" /mnt/us/legado-kindle/config.json
echo ===LOG===
grep -a -E "timing|fb update" /mnt/us/legado-kindle/legado.log | tail -10
echo ===ERR===
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -4
ls -l /mnt/us/legado-kindle/l*.pgm 2>/dev/null
