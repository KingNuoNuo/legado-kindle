export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
R17=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
echo "== check deps in 5.17.1 =="
for f in /usr/lib/libace_log.so /usr/lib/libgcc_s.so.1 /lib/libgcc_s.so.1 /usr/lib/libc.so.6; do
  printf "%s: " "$f"; /usr/sbin/debugfs -R "stat $f" $R17 2>&1 | grep -E 'Inode:|File not found' | head -1
done
echo "== stop pw12 =="
python3 scripts/eink-qmp.py --machine pw12 quit 2>&1 | tail -1
sleep 3
rm -f machines/pw12/pw12.serial.sock
echo "== inject ipc components =="
/usr/sbin/debugfs -w -R "write /tmp/l18/ipcservicemanager /usr/bin/ipcservicemanager" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "set_inode_field /usr/bin/ipcservicemanager mode 0100755" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "set_inode_field /usr/bin/ipcservicemanager uid 0" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "set_inode_field /usr/bin/ipcservicemanager gid 0" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "write /tmp/l18/libipcn.so.0.1.0 /usr/lib/libipcn.so.0.1.0" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "set_inode_field /usr/lib/libipcn.so.0.1.0 mode 0100755" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "set_inode_field /usr/lib/libipcn.so.0.1.0 uid 0" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "set_inode_field /usr/lib/libipcn.so.0.1.0 gid 0" $R17 >/dev/null 2>&1
/usr/sbin/debugfs -w -R "symlink /usr/lib/libipcn.so.0 libipcn.so.0.1.0" $R17 2>&1 | tail -1
/usr/sbin/debugfs -w -R "symlink /usr/lib/libipcn.so libipcn.so.0.1.0" $R17 2>&1 | tail -1
echo "== verify inode =="
/usr/sbin/debugfs -R "stat /usr/bin/ipcservicemanager" $R17 2>&1 | grep -E 'Inode:|Size:|Type:' | head -3
/usr/sbin/debugfs -R "stat /usr/lib/libipcn.so.0" $R17 2>&1 | grep -E 'Inode:|Fast link|File not found' | head -3
/usr/sbin/e2fsck -fn $R17 2>&1 | tail -4
echo "== recreate pw12 =="
./eink delete pw12 2>&1 | tail -2
./eink create pw12 --model kindle-paperwhite-6 --profile production --firmware 5.17.1.0.4 2>&1 | tail -4
echo "CREATE_RC=$?"
nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink run pw12 --vnc 0.0.0.0:0 --serial-socket --qmp-socket; echo RUN_RC=$?; date' > /home/jinyu/pw12-run.log 2>&1 < /dev/null &
sleep 5
python3 scripts/eink-qmp.py --machine pw12 status 2>&1 | head -4
ss -ltn | grep ':5900' || true