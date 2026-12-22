sleep 45
cd /home/jinyu/eink-emulator
echo "== serial grep =="
grep -a -E 'framework:starting|Showing KPP|Home|appStarted|KPP' machines/pw186/pw186.serial.log | tail -8
echo "== guest =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; for p in /proc/[0-9]*; do c=$(tr "\0" " " < "$p/cmdline" 2>/dev/null); [ -n "$c" ] && echo "$p $c"; done | grep -E "java|framework|appmgrd|lab126_gui|kaf" | head -8; tail -5 /tmp/framework.err 2>/dev/null' 2>&1 | tail -14
echo "== screenshot =="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-shot3.ppm 2>&1 | tail -1