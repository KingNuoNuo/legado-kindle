/var/local/kmc/bin/kpm update 2>&1 | tail -3
/var/local/kmc/bin/kpm -y install legado-kindle 2>&1 | tail -8
grep -A2 '"version"' /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json | head -4
