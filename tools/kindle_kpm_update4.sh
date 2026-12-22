set -x
/var/local/kmc/bin/kpm update 2>&1 | tail -6
/var/local/kmc/bin/kpm -y install legado-kindle 2>&1 | tail -14
set +x
grep -A3 '"version"' /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json | head -5
ls -l /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh
