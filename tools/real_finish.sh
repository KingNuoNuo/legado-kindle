mkdir -p /mnt/us/legado-verify/archive
mv /mnt/us/booksources/verify_mock.json /mnt/us/legado-verify/archive/ 2>/dev/null || true
mv /mnt/us/replaces/verify_replace.json /mnt/us/legado-verify/archive/ 2>/dev/null || true
mv /mnt/us/legado-023.kpkg /mnt/us/legado-verify/archive/ 2>/dev/null || true
echo "---DIRS---"; ls -la /mnt/us/booksources /mnt/us/replaces
lipc-set-prop com.lab126.powerd preventScreenSaver 0 2>/dev/null || true
nohup sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh >/tmp/legado-live.out 2>&1 </dev/null &
sleep 4
echo "---PS---"; ps -ef | grep -E "legado-kindle-run|run.sh" | grep -v grep | head -5
echo "---LOG---"; tail -8 /mnt/us/legado-kindle/legado.log
echo "---SS---"; lipc-get-prop com.lab126.powerd preventScreenSaver 2>/dev/null
