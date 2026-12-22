#!/bin/sh
set -e
cp /mnt/us/legado-kindle/config.json /tmp/config-pre0324.bak 2>/dev/null || true
cp /mnt/us/legado-kindle/library.json /tmp/library-pre0324.bak 2>/dev/null || true
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "legado-kindle/app/run.sh|packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
sleep 2
killall -CONT awesome 2>/dev/null || true
lipc-set-prop com.lab126.pillow disableEnablePillow enable 2>/dev/null || true
lipc-set-prop com.lab126.appmgrd start app://com.lab126.booklet.home 2>/dev/null || true
sleep 1
rm -rf /mnt/us/kmc/kpm/packages/legado-kindle
mkdir -p /mnt/us/kmc/kpm/packages/legado-kindle
cd /mnt/us/kmc/kpm/packages/legado-kindle
tar xzf /mnt/us/legado-0324.kpkg
sh install.sh
chmod +x app/run.sh app/legado-kindle app/legado-worker
echo "== manifest =="
grep -A2 '"version"' manifest.json | head -3
mkdir -p /mnt/us/legado-kindle
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/legado-worker /mnt/us/legado-kindle/legado-worker
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
cp -f app/ui-font.ttf /mnt/us/legado-kindle/ui-font.ttf
chmod +x /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/legado-worker /mnt/us/legado-kindle/run.sh 2>/dev/null || true
echo "== md5 =="
md5sum app/legado-kindle /mnt/us/legado-kindle/legado-kindle app/ui-font.ttf /mnt/us/legado-kindle/ui-font.ttf
echo DEPLOY_OK
