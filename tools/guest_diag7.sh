cd /home/jinyu/eink-emulator
echo "== local guest-overrides bellatrix =="
ls guest-overrides/bellatrix | head -50
echo "== source rootfs search =="
R=firmware/versions/kindle-paperwhite-6/5.17.1.0.4/rootfs.img
debugfs -R 'ls -l /usr/bin' $R 2>/dev/null | grep -i -E 'ipc|devcap' | head -10
debugfs -R 'stat /usr/bin/ipcservicemanager' $R 2>&1 | head -5
echo "== guest conf =="
timeout 10 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo ENVFILE:; ls -l /etc/upstart/env; head -30 /etc/upstart/env; echo SHPM:; cat /etc/upstart/system_setup_after_shpm.conf; echo ADDONS:; cat /etc/eink-addons.json 2>/dev/null; echo FINDIPC:; find / -xdev -iname "*ipc*" 2>/dev/null | head -20' 2>&1 | tail -60