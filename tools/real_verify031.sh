#!/bin/sh
rm -rf /mnt/us/legado-verify/data031
cp -a /mnt/us/legado-verify/data027 /mnt/us/legado-verify/data031 2>/dev/null || cp -a /mnt/us/legado-verify/data /mnt/us/legado-verify/data031
mkdir -p /mnt/us/legado-verify/shots
rm -f /mnt/us/legado-verify/shots/r031-*.pgm
chmod -R 777 /mnt/us/legado-verify/data031 /mnt/us/legado-verify/shots 2>/dev/null || true
cd /mnt/us/legado-verify
LEGADO_DATA=/mnt/us/legado-verify/data031 LEGADO_EXTRA_ARGS="--script /mnt/us/legado-verify/script031r.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh > /tmp/verify031.out 2>&1
echo "run_rc=$?"
echo "---LOG---"; grep -a -E "fb update|script tap|started|exit" /mnt/us/legado-verify/data031/legado.log | tail -20 | cut -c1-190
echo "---ERRORS---"; grep -a -i -E "panic|error|failed|超时|失败" /mnt/us/legado-verify/data031/legado.log | head -6
ls -l /mnt/us/legado-verify/shots/r031-*.pgm 2>/dev/null
