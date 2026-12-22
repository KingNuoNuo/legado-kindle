cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== GUEST PS APPS ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'ps -ef 2>/dev/null | grep -E "KPPMainApp|appmgrd|java|booklet|webreader|pillowd|Xorg|awesome|home" | grep -v grep | cut -c1-160 | head -15'
echo "=== MESSAGES TAIL ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'tail -40 /var/log/messages 2>/dev/null | cut -c1-220'
echo "=== UPSTART HOME/APP ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'initctl list 2>/dev/null | grep -E "home|app|frame|pillow|lab126" | head -12'
echo "=== SERIAL NEW INFO ==="
grep -a -E "^(info|debug|err) " machines/pw186/pw186.serial.log | tail -10 | tr -d "\r" | cut -c1-170
