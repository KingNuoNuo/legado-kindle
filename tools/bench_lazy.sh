#!/bin/sh
chmod +x /tmp/prof-eink3
echo ===NEW===
/tmp/prof-eink3 --data /mnt/us/legado-kindle --font /usr/java/lib/fonts/STHeitiMedium.ttf --render-pgm /tmp/new.pgm 2>&1 | tail -8
echo ===OLD===
/mnt/us/kmc/kpm/packages/legado-kindle/app/legado-kindle --data /mnt/us/legado-kindle --font /usr/java/lib/fonts/STHeitiMedium.ttf --render-pgm /tmp/old.pgm 2>&1 | tail -5
echo ===CMP===
cmp /tmp/old.pgm /tmp/new.pgm && echo SAME || echo DIFF
ls -l /tmp/old.pgm /tmp/new.pgm
rm -f /tmp/old.pgm /tmp/new.pgm
