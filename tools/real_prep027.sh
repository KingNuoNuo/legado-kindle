#!/bin/sh
rm -rf /mnt/us/legado-verify/data027
cp -a /mnt/us/legado-verify/data /mnt/us/legado-verify/data027
mkdir -p /mnt/us/legado-verify/shots
rm -f /mnt/us/legado-verify/shots/r027-*.pgm
chmod -R 777 /mnt/us/legado-verify/data027 /mnt/us/legado-verify/shots 2>/dev/null || true
ls -l /mnt/us/legado-verify/data027 | head -12
echo PREP_OK
