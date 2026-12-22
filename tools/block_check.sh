cd /home/jinyu/eink-emulator
R=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
echo "== source block 203316 =="
dd if=$R bs=1024 skip=203316 count=1 2>/dev/null | md5sum
dd if=$R bs=1024 skip=203316 count=1 2>/dev/null | od -An -tx1 -N 64
echo "== guest block read =="
timeout 10 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'dd if=/dev/mmcblk0p8 bs=1024 skip=203316 count=1 2>/dev/null | md5sum; dd if=/dev/mmcblk0p8 bs=1024 skip=203316 count=1 2>/dev/null | od -An -tx1 -N 64' 2>&1 | tail -6
echo "== source htree_dump =="
/usr/sbin/debugfs -R 'htree_dump /usr/lib' $R 2>&1 | head -30