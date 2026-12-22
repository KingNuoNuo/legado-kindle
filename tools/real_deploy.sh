set -e
lipc-set-prop com.lab126.powerd preventScreenSaver 1 2>/dev/null || true
cd /mnt/us/kmc/kpm/packages/legado-kindle
tar xzf /mnt/us/legado-023.kpkg
sh install.sh
cp -f app/legado-kindle /mnt/us/legado-kindle/legado-kindle
cp -f app/run.sh /mnt/us/legado-kindle/run.sh
chmod +x app/legado-kindle app/run.sh /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/run.sh
echo "---VERIFY---"
md5sum app/legado-kindle /mnt/us/legado-kindle/legado-kindle
ls -l app/legado-kindle app/run.sh /mnt/us/legado-kindle/legado-kindle /mnt/us/legado-kindle/run.sh
grep -E '"version"' app/manifest.json | head -2
echo "---PILLOW_PROC---"; ps 2>/dev/null | grep -i -E "pillow|KPPPillow" | grep -v grep | head -3
echo "---LOG_END---"; tail -3 /mnt/us/legado-kindle/legado.log
