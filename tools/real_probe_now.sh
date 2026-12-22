#!/bin/sh
echo REAL_OK
date
uptime 2>/dev/null || true
ps -ef | grep -E "[y]uedu-eink|[y]uedu-worker" | head -8
ls -l /mnt/us/legado-kindle/legado-kindle /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json 2>/dev/null
grep -m1 '"version"' /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json 2>/dev/null
