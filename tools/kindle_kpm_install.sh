set -x
/var/local/kmc/bin/kpm add-repo http://10.0.0.124:8765/manifest.json
/var/local/kmc/bin/kpm update
/var/local/kmc/bin/kpm install -y legado-kindle
rc=$?
set +x
echo "install_rc=$rc"
echo "== repo list =="
/var/local/kmc/bin/kpm list-repo 2>&1
echo "== pkg files =="
ls -la /mnt/us/kmc/kpm/packages/legado-kindle 2>&1
ls -la /mnt/us/kmc/kpm/packages/legado-kindle/app 2>&1
echo "== scriptlet =="
ls -l /mnt/us/documents/legado-kindle.sh 2>&1
cat /mnt/us/documents/legado-kindle.sh 2>/dev/null
echo "== data dir =="
ls -la /mnt/us/legado-kindle | head -20
