echo "== version =="
grep -A2 '"version"' /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json | head -4
ls -l /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh /mnt/us/kmc/kpm/packages/legado-kindle/app/legado-kindle
echo "== ps =="
ps -ef | grep -E "kpm|legado" | grep -v grep | head
echo "== keep awake =="
lipc-get-prop com.lab126.powerd preventScreenSaver 2>&1
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>&1; echo "set_rc=$?"
lipc-get-prop com.lab126.powerd preventScreenSaver 2>&1
echo "== active =="
lipc-get-prop com.lab126.appmgrd activeApp 2>&1
