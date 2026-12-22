timeout 12 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo RUN_DEVCAP:; /usr/bin/devcap-daemon 2>&1 | head -3; echo ERR_FILES:; ls -l /tmp/*.err 2>/dev/null; cat /tmp/ipcservicemanager.err 2>/dev/null | head -3; cat /tmp/devcap.err 2>/dev/null | head -3; echo FIND_LIBS:; find / -name "libipcn*" -o -name "libstackdump*" -o -name "liblab126utils*" 2>/dev/null | head -10; echo RUN_LIPC:; /usr/bin/lipc-daemon --help 2>&1 | head -2' 2>&1 | tail -30
echo "== source 5.17.1 libs =="
cd /home/jinyu/eink-emulator
R17=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
for l in libipcn.so.0 libstackdump.so.1 liblab126utils.so.1 libgcc_s.so.1; do
  printf "%s: " "$l"
  for d in /lib /usr/lib /usr/local/lib; do /usr/sbin/debugfs -R "stat $d/$l" $R17 2>&1 | grep -q 'Inode:' && printf "%s " "$d"; done
  echo
done