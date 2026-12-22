sleep 50
cd /home/jinyu/eink-emulator
echo "== serial grep =="
grep -a -E 'framework:starting|Home|appStarted|frameworkStarted|KPP' machines/pw186/pw186.serial.log | tail -8
echo "== guest uptime / log =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; grep -E "frameworkStarted|Home|appStarted|KPP" /var/log/messages | tail -6; tail -4 /var/log/messages' 2>&1 | tail -12
echo "== screenshot =="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-shot4.ppm 2>&1 | tail -1