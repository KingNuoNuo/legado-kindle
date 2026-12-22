#!/bin/sh
set -e
cp /mnt/us/legado-kindle/config.json /tmp/config-pre036.bak 2>/dev/null || true
cp /mnt/us/legado-kindle/library.json /tmp/library-pre036.bak 2>/dev/null || true
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "legado-kindle/app/run.sh|packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
rm -rf /mnt/us/kmc/kpm/packages/legado-kindle
mkdir -p /mnt/us/kmc/kpm/packages/legado-kindle
cd /mnt/us/kmc/kpm/packages/legado-kindle
tar xzf /mnt/us/legado-036.kpkg
sh install.sh
chmod +x app/run.sh app/legado-kindle app/legado-titan 2>/dev/null || true
grep -A2 '"version"' manifest.json | head -4
mkdir -p /mnt/us/legado-kindle
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
chmod +x /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/run.sh 2>/dev/null || true
/tmp/legado-kindle-run --version 2>/dev/null || /mnt/us/legado-kindle/legado-kindle --version
echo DEPLOY036_OK
