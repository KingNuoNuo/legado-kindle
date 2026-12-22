#!/bin/sh
P=com.lab126.powerd
cp /mnt/us/legado-kindle/config.json /tmp/config-pre-lz.bak
cp /mnt/us/legado-kindle/library.json /tmp/library-pre-lz.bak
sed -i 's/"brightness": 24/"brightness": 5/' /mnt/us/legado-kindle/config.json
echo "pre config: $(grep -E 'brightness|amber' /mnt/us/legado-kindle/config.json | tr '\n' ' ')"
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
rm -f /mnt/us/legado-kindle/lz*.pgm
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
LEGADO_EXTRA_ARGS="--script /tmp/script_real_lz.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/reallz.out 2>&1
echo run_rc=$?
echo "post config: $(grep -E 'brightness|amber' /mnt/us/legado-kindle/config.json | tr '\n' ' ')"
echo "hw fl=$(lipc-get-prop $P flIntensity) amber=$(lipc-get-prop $P currentAmberLevel)"
ls -l /mnt/us/legado-kindle/lz*.pgm 2>/dev/null
grep -a -i -E "panic|error|failed" /mnt/us/legado-kindle/legado.log | tail -3
