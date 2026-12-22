sleep 25
cd /home/jinyu/eink-emulator
echo "== serial milestones =="
grep -a -E 'framework:starting|fs99|sys99|appmgrd|lab126|opkg|bootstrap|home' machines/pw12/pw12.serial.log | tail -10
echo "== serial tail =="
tail -6 machines/pw12/pw12.serial.log
echo "== ssh checks =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'uptime; ls /var/local/eink-addons 2>&1 | head; cat /var/local/eink-addons/opkg.log 2>/dev/null | tail -5; ps w | grep -E "framework|appmgrd|lab126" | grep -v grep | head -5' 2>&1 | tail -12
echo "== screenshot =="
python3 scripts/eink-qmp.py --machine pw12 screendump /home/jinyu/pw12-shot2.ppm 2>&1 | tail -1