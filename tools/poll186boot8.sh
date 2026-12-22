sleep 55
cd /home/jinyu/eink-emulator
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; echo APP:; lipc-get-prop com.lab126.appmgrd currentApp 2>&1 | head -2; lipc-get-prop com.lab126.powerd frameworkStarted 2>&1 | head -2; echo MSG:; grep -E "appStarted|frameworkStarted|Home|KPP" /var/log/messages | tail -6' 2>&1 | tail -14
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-shot6.ppm 2>&1 | tail -1