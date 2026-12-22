cd /home/jinyu/eink-emulator
R18=firmware/versions/kindle-paperwhite-6/5.18.6/rootfs.img
R17=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
echo "== 5.18.6 libipcn files =="
/usr/sbin/debugfs -R 'ls -l /usr/lib' $R18 2>/dev/null | grep -i -E 'ipcn|libperf_util|libstackdump|liblab126utils' | head -12
echo "== 5.17.1 same =="
/usr/sbin/debugfs -R 'ls -l /usr/lib' $R17 2>/dev/null | grep -i -E 'ipcn|libperf_util|libstackdump|liblab126utils' | head -12
echo "== dump 5.18.6 libs & dump ipcsm =="
rm -rf /tmp/l18 && mkdir -p /tmp/l18
/usr/sbin/debugfs -R 'dump /usr/bin/ipcservicemanager /tmp/l18/ipcservicemanager' $R18 >/dev/null 2>&1
for f in $(/usr/sbin/debugfs -R 'ls -l /usr/lib' $R18 2>/dev/null | grep -i 'libipcn' | awk '{print $NF}'); do
  /usr/sbin/debugfs -R "dump /usr/lib/$f /tmp/l18/$f" $R18 >/dev/null 2>&1
done
ls -l /tmp/l18
for f in /tmp/l18/*; do echo "-- $f"; readelf -d "$f" 2>/dev/null | grep NEEDED; done
echo "== libipcn in 5.18.6 subdirs? =="
/usr/sbin/debugfs -R 'ls -l /usr/java/lib' $R18 2>/dev/null | grep -i ipcn | head -5