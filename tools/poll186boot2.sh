sleep 55
cd /home/jinyu/eink-emulator
echo "== serial milestones =="
grep -a -E 'framework:starting|opkg|eink-addons|jb.sh|framework_setup' machines/pw186/pw186.serial.log | tail -10
echo "== tail =="
tail -6 machines/pw186/pw186.serial.log
echo "== ssh procs =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; ps w | grep -v "^ *PID" | wc -l; ps w | grep -E "framework|appmgrd|lab126|java" | head -5; ls -la /var/local/eink-addons 2>&1 | head -4; cat /tmp/framework.err 2>/dev/null | tail -3' 2>&1 | tail -14
echo "== screenshot =="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-shot.ppm 2>&1 | tail -1
ls -lh /home/jinyu/pw186-shot.ppm 2>/dev/null