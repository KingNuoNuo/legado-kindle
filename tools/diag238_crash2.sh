cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== AROUND 01:10 MESSAGES ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'grep -a -E "01:0[89]:|01:1[0-3]:" /var/log/messages | grep -i -E "kppmain|crash|signal|exit|respawn|kill|oom|error|died|stopped" | head -30 | cut -c1-200'
echo "=== SERIAL 01:10 ==="
grep -a -E "kppmain|KPPMain|crash|signal|exit|respawn|stop|died|fault" machines/pw186/pw186.serial.log | tail -15 | tr -d "\r" | cut -c1-180
echo "=== INIT KPP ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'initctl status kppmainapp 2>&1 | head -2; ps -ef | grep -E "KPPMainApp|kpp" | grep -v grep | cut -c1-100 | head -5'
