chi=1
/var/local/kmc/bin/kpm update 2>&1 | tail -6
/var/local/kmc/bin/kpm -y install legado-kindle 2>&1 | tail -20
echo "== installed manifest =="
cat /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json
echo
ls -l /mnt/us/kmc/kpm/packages/legado-kindle/app/legado-kindle
