sleep 50
cd /home/jinyu/eink-emulator
echo "== serial milestones =="
grep -a -E 'framework:starting|fs99|sys99|opkg|KPP' machines/pw12/pw12.serial.log | tail -8
echo "== ssh diag =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; echo LIB:; ls /usr/lib 2>/dev/null | wc -l; echo RUNIPC:; command -v ipcservicemanager; /usr/bin/devcap-daemon --help 2>&1 | head -2; echo ERR:; grep -i -E "status 127|EXT4-fs error" /var/log/messages | tail -4; echo PROCS:; ps w | grep -E "ipcservice|devcap|appmgrd" | head -4' 2>&1 | tail -18