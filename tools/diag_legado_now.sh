cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo '=== GUEST PS ==='
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 'ps -ef 2>/dev/null | grep -i -E "legado|eink-rs|reader" | grep -v grep | cut -c1-160; echo ---; ls -la --time-style=+%H:%M /mnt/us/extensions 2>/dev/null; echo ---; ls -la --time-style=+%H:%M /mnt/us/extensions/legado* 2>/dev/null | head -20' 2>&1 | head -40
echo '=== GUEST LOGS ==='
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'ls -lat /tmp/*.log /var/log/*legado* /var/log/messages 2>/dev/null | head -12; echo ---; tail -25 /var/log/messages 2>/dev/null | cut -c1-200' 2>&1 | head -45
echo '=== SERVICE JOURNAL ==='
journalctl -u eink-pw186.service --no-pager -n 15 2>/dev/null | cut -c1-200
echo '=== SCREENDUMP ==='
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/now-238.ppm 2>&1 | tail -1
python3 /home/jinyu/tools/ppm2png.py /home/jinyu/now-238.ppm /home/jinyu/now-238.png 2>&1 | tail -2 || true
ls -la /home/jinyu/now-238.* 2>/dev/null