cd /home/jinyu/eink-emulator
echo "== host time =="; date
echo "== serial last 35 lines =="
tail -35 machines/pw12/pw12.serial.log | tr -d '\r'
echo "== guest diag =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; echo ---; ps w; echo ---; ls -la /var/local/eink-addons 2>&1 | head; ls -la /var/local/eink-addons/* 2>/dev/null | head -15; echo ---; tail -30 /var/log/eink-addons.log 2>/dev/null; tail -20 /var/log/messages 2>/dev/null' 2>&1 | tail -50