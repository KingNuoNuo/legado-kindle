cd /home/jinyu/eink-emulator
R17=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
echo "== source /usr entry =="
/usr/sbin/debugfs -R 'ls -l /usr' $R17 2>/dev/null | grep -E ' lib$| bin$'
echo "== source usr/lib sample =="
/usr/sbin/debugfs -R 'ls -l /usr/lib' $R17 2>/dev/null | head -15
echo "== source usr/lib total =="
/usr/sbin/debugfs -R 'ls -l /usr/lib' $R17 2>/dev/null | wc -l
echo "== source lib total =="
/usr/sbin/debugfs -R 'ls -l /lib' $R17 2>/dev/null | wc -l
echo "== guest libs =="
timeout 10 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo USRLIB_SAMPLE:; ls /usr/lib | head -15; echo USRLIB_COUNT:; ls /usr/lib | wc -l; echo LIB_COUNT:; ls /lib | wc -l; echo LIBSTACK:; ls -la /lib/libstackdump* /usr/lib/libstackdump* 2>&1 | head -6; echo LIBC_SCAN:; grep -n -A12 "libc_scan()" /etc/upstart/functions 2>/dev/null | head -20' 2>&1 | tail -45