sleep 45
cd /home/jinyu/eink-emulator
echo "== serial milestones =="
grep -a -E 'framework:starting|fs99|sys99|opkg|eink-addons' machines/pw186/pw186.serial.log | tail -8
echo "== serial tail =="
tail -5 machines/pw186/pw186.serial.log
echo "== ssh =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; echo LIBCOUNT:; ls /usr/lib 2>/dev/null | wc -l; echo PROCS:; ps w | grep -E "framework|appmgrd|lab126|lipc|ipcservice|javauser" | head -8; echo ERR:; grep -i -E "status 127|init.exe" /var/log/messages | tail -4' 2>&1 | tail -20