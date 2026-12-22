cd /home/jinyu/eink-emulator
for V in 5.17.1.0.4 5.18.6; do
  R=firmware/versions/kindle-paperwhite-6/$V/rootfs.img
  echo "== $V =="
  /usr/sbin/debugfs -R 'stat /usr/bin/ipcservicemanager' $R 2>&1 | grep -E 'Inode|Size|File not found' | head -3
  /usr/sbin/debugfs -R 'ls -l /usr/bin' $R 2>/dev/null | grep -i -E 'ipcservice|ipc.*manager|devcap' | head -5
  /usr/sbin/debugfs -R 'stat /usr/bin/devcap' $R 2>&1 | grep -E 'Inode|Size|File not found' | head -2
  /usr/sbin/dumpe2fs -h $R 2>/dev/null | grep -E 'Free blocks|Free inodes'
done