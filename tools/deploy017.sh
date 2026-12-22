#!/bin/sh
for p in $(pidof legado-kindle-run 2>/dev/null); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep "app/run[.]sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
killall -TERM reader.lua 2>/dev/null || true
sleep 1
killall -KILL reader.lua 2>/dev/null || true
echo "== extract 0.1.7 =="
rm -rf /mnt/us/kmc/kpm/packages/legado-kindle
mkdir -p /mnt/us/kmc/kpm/packages/legado-kindle
cd /mnt/us/kmc/kpm/packages/legado-kindle || exit 1
tar xzf /tmp/legado-kindle_0.1.7_kindlehf.kpkg || exit 1
sh install.sh
chmod +x app/run.sh 2>/dev/null || true
grep -A2 '"version"' manifest.json | head -4
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
chmod +x /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/run.sh 2>/dev/null || true
for f in /mnt/us/documents/*SSH.sh; do [ -e "$f" ] && rm -f "$f"; done
chmod +x /mnt/us/documents/open-ssh.sh /mnt/us/documents/close-ssh.sh 2>/dev/null || true
echo "== binary sanity =="
/mnt/us/legado-kindle/legado-kindle --data /mnt/us/legado-kindle --list
echo "== docs =="
ls -l /mnt/us/documents/*.sh /mnt/us/legado-kindle/icon.png /mnt/us/legado-kindle/ssh/icon-*.png 2>&1
head -4 /mnt/us/documents/legado-kindle.sh /mnt/us/documents/open-ssh.sh /mnt/us/documents/close-ssh.sh
echo "== launch 0.1.7 =="
rm -f /mnt/us/legado-kindle/legado.log /tmp/live.out
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/live.out 2>&1 </dev/null &
sleep 3
cat /mnt/us/legado-kindle/legado.log 2>/dev/null
