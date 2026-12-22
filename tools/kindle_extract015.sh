rm -rf /mnt/us/kmc/kpm/packages/legado-kindle
mkdir -p /mnt/us/kmc/kpm/packages/legado-kindle
cd /mnt/us/kmc/kpm/packages/legado-kindle || exit 1
tar xzf /tmp/legado-kindle_0.1.5_kindlehf.kpkg
sh install.sh
chmod +x app/run.sh 2>/dev/null || true
echo "== installed =="
grep -A2 '"version"' manifest.json | head -4
ls -l app/run.sh app/legado-kindle launch.sh install.sh
