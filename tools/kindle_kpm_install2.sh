set -x
/var/local/kmc/bin/kpm -y install legado-kindle
rc=$?
set +x
echo "install_rc=$rc"
echo "== pkg files =="
ls -la /mnt/us/kmc/kpm/packages/legado-kindle 2>&1
ls -la /mnt/us/kmc/kpm/packages/legado-kindle/app 2>&1
echo "== scriptlet =="
ls -l /mnt/us/documents/legado-kindle.sh 2>&1
cat /mnt/us/documents/legado-kindle.sh 2>/dev/null
echo "== search =="
/var/local/kmc/bin/kpm search legado 2>&1 | head -20
