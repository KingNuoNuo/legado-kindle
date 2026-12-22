sleep 55
cd /home/jinyu/eink-emulator
echo "== serial milestones =="
grep -a -E 'framework:starting|fs99|sys99|KPP' machines/pw12/pw12.serial.log | tail -6
echo "== guest =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; echo LIB:; ls /usr/lib | wc -l; echo IPC:; ls -l /usr/bin/ipcservicemanager /usr/lib/libipcn.so.0; echo DEVCAP_TEST:; /usr/bin/devcap-daemon --help 2>&1 | head -1; echo RUNNING:; for p in /proc/[0-9]*; do n=$(cat "$p/comm" 2>/dev/null); case "$n" in ipcservicemanager|appmgrd|lipc-daemon|devcap-daemon|framework) echo "$p $n";; esac; done | head; echo ERR:; cat /tmp/ipcservicemanager.err 2>/dev/null | head -3; grep -i -E "status 127|EXT4-fs error|ipcservicemanager" /var/log/messages | tail -5' 2>&1 | tail -22