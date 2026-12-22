cd /home/jinyu/eink-emulator
R=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
ls -lh $R
echo "== source rootfs stat ipc =="
/usr/sbin/debugfs -R 'stat /usr/bin/ipcservicemanager' $R 2>&1 | head -6
echo "== source /usr/bin ipc* =="
/usr/sbin/debugfs -R 'ls -l /usr/bin' $R 2>/dev/null | grep -i -E 'ipc|devcap' | head -12
echo "== source /usr/local/bin =="
/usr/sbin/debugfs -R 'ls -l /usr/local/bin' $R 2>/dev/null | head -12
echo "== source rootfs files around init =="
/usr/sbin/debugfs -R 'stat /sbin/init.exe' $R 2>&1 | head -4
echo "== guest env/upstart =="
timeout 10 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo ENVFILE:; ls -l /etc/upstart/env; cat /etc/upstart/env | head -40; echo IPCLIST:; ls -l /etc/upstart | grep -i ipc; echo DPKG:; ls /var/local/ | head' 2>&1 | tail -30