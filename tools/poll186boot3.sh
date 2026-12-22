sleep 55
cd /home/jinyu/eink-emulator
echo "== serial grep =="
grep -a -E 'framework:starting|opkg|eink-addons|Home|appmgrd|lab126' machines/pw186/pw186.serial.log | tail -8
echo "== serial tail =="
tail -4 machines/pw186/pw186.serial.log
echo "== guest procs =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; echo P:; for p in /proc/[0-9]*; do c=$(tr "\0" " " < "$p/cmdline" 2>/dev/null); [ -n "$c" ] && echo "$p $c"; done | grep -v "sshd\|dropbear\|sh -c" | head -12; echo ADDONS:; ls -la /var/local/eink-addons | head; tail -8 /var/log/messages' 2>&1 | tail -30