#!/bin/sh
P=com.lab126.powerd
cp /mnt/us/legado-kindle/config.json /tmp/config-realqb.bak
cp /mnt/us/legado-kindle/library.json /tmp/library-realqb.bak
echo "before fl=$(lipc-get-prop $P flIntensity) amber=$(lipc-get-prop $P currentAmberLevel) rawA=$(lipc-get-prop $P amberOneRawIntensity)"
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
rm -f /mnt/us/legado-kindle/qb*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_qb.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/realqb.out 2>&1
echo run_rc=$?
echo "after fl=$(lipc-get-prop $P flIntensity) amber=$(lipc-get-prop $P currentAmberLevel) rawA=$(lipc-get-prop $P amberOneRawIntensity) bl0=$(cat /sys/class/backlight/fp9967-bl0/brightness) bl1=$(cat /sys/class/backlight/fp9967-bl1/brightness)"
grep -E 'brightness|amber' /mnt/us/legado-kindle/config.json
ls -l /mnt/us/legado-kindle/qb*.pgm 2>/dev/null
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
