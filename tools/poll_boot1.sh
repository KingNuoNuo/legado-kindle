sleep 30
cd /home/jinyu/eink-emulator
echo "== serial tail =="
tail -12 machines/pw12/pw12.serial.log
echo "== milestones =="
grep -a -E 'framework:starting|Linux version|opkg|eink-addons|login:' machines/pw12/pw12.serial.log | tail -8
echo "== ssh =="
timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo SSH_OK; cat /etc/version.txt 2>/dev/null; uptime' 2>&1 | tail -4
echo "== screenshot =="
python3 scripts/eink-qmp.py --machine pw12 screendump /home/jinyu/pw12-shot1.png 2>&1 | tail -2
ls -lh /home/jinyu/pw12-shot1.png 2>&1