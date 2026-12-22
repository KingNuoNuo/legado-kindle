echo "== kpm help =="
/var/local/kmc/bin/kpm 2>&1 | head -60
echo "== kpm --help =="
/var/local/kmc/bin/kpm --help 2>&1 | head -60
echo "== kpm dirs =="
ls -la /mnt/us/kmc/kpm 2>/dev/null | head
ls -la /mnt/us/kmc/kpm/packages 2>/dev/null | head
cat /mnt/us/kmc/kpm/packages.list 2>/dev/null
ls /etc/kpm 2>/dev/null
cat /etc/kpm/kpm_mirrors.conf 2>/dev/null | head -20
