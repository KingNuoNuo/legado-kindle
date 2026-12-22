sleep 45
cd /home/jinyu/eink-emulator
echo "== serial milestones =="
grep -a -E 'framework:starting|fs99|sys99|opkg|KPP' machines/pw186/pw186.serial.log | tail -8
echo "== guest =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; ls /var/local/eink-addons/ 2>/dev/null; ls -l /var/local/java/prefs/com.lab126.booklet.home.preferences 2>/dev/null; grep -i -E "status 127|EXT4-fs error|ipcservicemanager" /var/log/messages | tail -4' 2>&1 | tail -10
echo "== service =="
systemctl is-active eink-pw186.service
python3 scripts/eink-qmp.py --machine pw186 status 2>&1 | head -5