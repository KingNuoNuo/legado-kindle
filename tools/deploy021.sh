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
tar xzf /tmp/legado-kindle_0.2.1_kindlehf.kpkg || exit 1
sh install.sh
chmod +x app/run.sh 2>/dev/null || true
grep -A2 '"version"' manifest.json | head -4
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
chmod +x /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/run.sh 2>/dev/null || true
echo "== test script =="
rm -f /mnt/us/legado-kindle/legado.log /mnt/us/legado-kindle/v021-*.pgm
LEGADO_EXTRA_ARGS="--script /tmp/v021-script.txt" sh /mnt/us/legado-kindle/run.sh
echo "script_rc=$?"
tail -40 /mnt/us/legado-kindle/legado.log
ls -l /mnt/us/legado-kindle/v021-*.pgm
echo "== launch live =="
rm -f /mnt/us/legado-kindle/legado.log
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/live.out 2>&1 </dev/null &
sleep 3
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
