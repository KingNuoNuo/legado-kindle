/var/local/kmc/bin/kpm update 2>&1 | tail -4
/var/local/kmc/bin/kpm -y install legado-kindle 2>&1 | tail -12
grep '"version"' -A3 /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json | head -5
ls -l /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh /mnt/us/kmc/kpm/packages/legado-kindle/app/legado-kindle
