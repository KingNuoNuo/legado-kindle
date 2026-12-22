cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- dmesg tail ---"; dmesg 2>/dev/null | tail -12
echo "--- grep g_ether in etc/usr ---"; grep -rl "g_ether" /etc /usr/sbin /usr/bin /lib/udev 2>/dev/null | head -10
echo "--- usb related procs ---"; ps -ef 2>/dev/null | grep -i -E "usb|volumd|udc|mtp" | grep -v grep | cut -c1-110 | head -10
echo "--- messages tail ---"; tail -15 /var/log/messages 2>/dev/null | cut -c1-180
' 2>&1 | head -60
