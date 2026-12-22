cd /home/jinyu/eink-emulator
R17=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
R18=firmware/versions/kindle-paperwhite-6/5.18.6/rootfs.img
/usr/sbin/debugfs -R 'dump /usr/bin/ipcservicemanager /tmp/ipcsm' $R18 2>&1 | tail -1
ls -l /tmp/ipcsm
echo "== NEEDED =="
readelf -d /tmp/ipcsm 2>/dev/null | grep NEEDED
echo "== libs in 5.17.1 =="
for l in libc.so.6 libpthread.so.0 librt.so.1 libdl.so.2 liblog.so libcutils.so libbinder.so libutils.so; do
  printf "%s: " "$l"
  /usr/sbin/debugfs -R "stat /lib/$l" $R17 2>&1 | grep -q 'Inode:' && echo -n "lib " || true
  /usr/sbin/debugfs -R "stat /usr/lib/$l" $R17 2>&1 | grep -q 'Inode:' && echo -n "usrlib " || true
  echo
done
echo "== strings hints =="
strings /tmp/ipcsm | grep -E '\.so|android|binder|/dev/' | head -15
echo "== devcap conf both =="
for V in 5.17.1.0.4 5.18.6; do
  R=firmware/versions/kindle-paperwhite-6/$V/rootfs.img
  echo "-- $V --"
  /usr/sbin/debugfs -R 'cat /etc/upstart/devcap.conf' $R 2>/dev/null | head -20
done