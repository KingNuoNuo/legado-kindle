sleep 50
cd /home/jinyu/eink-emulator
echo "== messages key =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; grep -E "frameworkStarted|appStarted|Home|home" /var/log/messages | tail -8; tail -4 /var/log/messages; lipc-get-prop com.lab126.appmgrd currentApp 2>&1 | head -2; lipc-get-prop com.lab126.powerd frameworkStarted 2>&1 | head -2' 2>&1 | tail -16
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-shot5.ppm 2>&1 | tail -1