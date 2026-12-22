kill 11531 2>/dev/null || true
sleep 1
rm -f /mnt/us/kmc/kpm/packages/tmp/legado-kindle_0.1.4_kindlehf.kpkg
/var/local/kmc/bin/kpm -y install legado-kindle 2>&1 | tail -18
echo "rc=$?"
grep -A3 '"version"' /mnt/us/kmc/kpm/packages/legado-kindle/manifest.json | head -5
ls -l /mnt/us/kmc/kpm/packages/legado-kindle/app/legado-kindle /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh
