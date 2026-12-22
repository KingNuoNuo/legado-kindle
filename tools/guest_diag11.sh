echo "== source debugfs =="
cd /home/jinyu/eink-emulator
R17=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
for f in /usr/lib/libstackdump.so.1 /usr/lib/libperf_util.so.1 /usr/lib/libipcn.so.0 /usr/lib/liblab126utils.so.1; do
  echo "-- $f"; /usr/sbin/debugfs -R "stat $f" $R17 2>&1 | grep -E 'Inode|Type|Size|Fast link|File not found' | head -4
done
echo "== guest ls =="
timeout 10 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'ls -la /usr/lib/libstackdump* /usr/lib/libperf_util* /usr/lib/libipcn* /usr/lib/liblab126utils* 2>&1; echo COUNT:; ls /usr/lib | wc -l; echo LINK:; ls -ld /usr/lib /lib; ls /lib | head; echo LDCONF:; cat /etc/ld.so.conf 2>/dev/null; ls -l /etc/ld.so.cache 2>&1' 2>&1 | tail -25