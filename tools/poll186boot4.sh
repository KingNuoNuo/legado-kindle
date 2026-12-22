sleep 55
cd /home/jinyu/eink-emulator
echo "== serial grep =="
grep -a -E 'framework:starting|KPP|Home|opkg|eink-addons|jbsh' machines/pw186/pw186.serial.log | tail -8
echo "== serial tail =="
tail -5 machines/pw186/pw186.serial.log
echo "== guest java/framework =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; ps w | grep -E "java|appmgrd|framework|lab126" | head -8; echo EINKADDONS:; ls -la /var/local/eink-addons | head -6; echo KPP:; cat /var/local/eink-addons/opkg-installed 2>/dev/null' 2>&1 | tail -16
echo "== screenshot =="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-shot2.ppm 2>&1 | tail -1