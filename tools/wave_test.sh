#!/bin/sh
for p in $(pidof legado-kindle-run 2>/dev/null); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep "app/run[.]sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
killall -TERM reader.lua 2>/dev/null || true
sleep 1
killall -KILL reader.lua 2>/dev/null || true
rm -rf /mnt/us/kmc/kpm/packages/legado-kindle
mkdir -p /mnt/us/kmc/kpm/packages/legado-kindle
cd /mnt/us/kmc/kpm/packages/legado-kindle || exit 1
tar xzf /tmp/legado-kindle_0.1.9_kindlehf.kpkg || exit 1
sh install.sh
chmod +x app/run.sh 2>/dev/null || true
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
chmod +x /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/run.sh 2>/dev/null || true
grep -A2 '"version"' manifest.json | head -4
echo "== GC16 wait =="
rm -f /mnt/us/legado-kindle/legado.log
LEGADO_WFM=GC16 LEGADO_WAIT=1 LEGADO_EXTRA_ARGS="--script /tmp/kindle-timing.txt" sh /mnt/us/legado-kindle/run.sh
echo "== GL16 wait =="
rm -f /mnt/us/legado-kindle/legado.log
LEGADO_WFM=GL16 LEGADO_WAIT=1 LEGADO_EXTRA_ARGS="--script /tmp/kindle-timing.txt" sh /mnt/us/legado-kindle/run.sh
echo "== DU async =="
rm -f /mnt/us/legado-kindle/legado.log
LEGADO_WFM=DU LEGADO_WAIT=0 LEGADO_EXTRA_ARGS="--script /tmp/kindle-timing.txt" sh /mnt/us/legado-kindle/run.sh
