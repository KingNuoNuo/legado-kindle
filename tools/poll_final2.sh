sleep 70
cd /home/jinyu/eink-emulator
echo "== serial milestones =="
grep -a -E 'framework:starting|KPP|lab126_gui|opkg' machines/pw186/pw186.serial.log | tail -8
echo "== guest =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; ps w | head -3; tail -3 /proc/uptime' 2>&1 | tail -5
echo "== screenshot =="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-final1.ppm 2>&1 | tail -1
ls -lh /home/jinyu/pw186-final1.ppm 2>/dev/null
tesseract /home/jinyu/pw186-final1.ppm stdout 2>/dev/null | head -15