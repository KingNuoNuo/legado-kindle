#!/bin/sh
set -e
cp /mnt/us/legado-kindle/config.json /tmp/config-pre0320.bak 2>/dev/null || true
cp /mnt/us/legado-kindle/library.json /tmp/library-pre0320.bak 2>/dev/null || true
for p in $(ps -ef | grep -E 'legado-kindle-run|legado-worker-run' | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E 'legado-kindle/app/run.sh|packages/legado-kindle/app/run.sh' | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 1
cd /mnt/us/kmc/kpm/packages/legado-kindle
tar xzf /mnt/us/legado-0320.kpkg
chmod +x app/run.sh app/legado-kindle app/legado-worker
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/legado-worker /mnt/us/legado-kindle/legado-worker
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
cp -f app/ui-font.ttf /mnt/us/legado-kindle/ui-font.ttf
chmod +x /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/legado-worker /mnt/us/legado-kindle/run.sh
echo DEPLOY_OK
