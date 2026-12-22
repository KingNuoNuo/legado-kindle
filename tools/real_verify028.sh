#!/bin/sh
mkdir -p /mnt/us/legado-verify/shots /mnt/us/legado-verify/data028
rm -f /mnt/us/legado-verify/shots/r028-*.pgm
cp -a /mnt/us/legado-verify/data027/. /mnt/us/legado-verify/data028/ 2>/dev/null || true
chmod -R 777 /mnt/us/legado-verify/data028 /mnt/us/legado-verify/shots 2>/dev/null || true
cd /mnt/us/legado-verify
LEGADO_DATA=/mnt/us/legado-verify/data028 LEGADO_EXTRA_ARGS="--script /mnt/us/legado-verify/script028.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/verify028.out 2>&1
echo "run_rc=$?"
echo "---LOG---"; grep -a -E "fb update|script tap|ui font|started|exit" /mnt/us/legado-verify/data028/legado.log | tail -38 | cut -c1-200
echo "---ERRORS---"; grep -a -i -E "panic|error|failed|超时|失败" /mnt/us/legado-verify/data028/legado.log | head -10
echo "---SHOTS---"; ls -l /mnt/us/legado-verify/shots/r028-*.pgm 2>/dev/null
