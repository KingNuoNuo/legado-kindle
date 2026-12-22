#!/bin/sh
sh /mnt/us/real_prep027.sh
cp -f /mnt/us/legado-verify/library027.json /mnt/us/legado-verify/data027/library.json
cd /mnt/us/legado-verify
LEGADO_DATA=/mnt/us/legado-verify/data027 LEGADO_EXTRA_ARGS="--script /mnt/us/legado-verify/script027.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/verify027.out 2>&1
echo "run_rc=$?"
echo "---OUT---"; tail -15 /tmp/verify027.out | cut -c1-200
echo "---LOG---"; tail -25 /mnt/us/legado-verify/data027/legado.log | cut -c1-220
echo "---ERRORS---"; grep -a -i -E "panic|error|failed|超时|失败" /mnt/us/legado-verify/data027/legado.log | head -10
echo "---SHOTS---"; ls -l /mnt/us/legado-verify/shots/r027-*.pgm 2>/dev/null
