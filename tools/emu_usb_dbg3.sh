cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'ps -ef 2>/dev/null | grep -i -E "usb|volumd|udc" | grep -v grep | cut -c1-120 | head -12'
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'tail -40 /var/log/messages 2>/dev/null | grep -i -E "usb|g_ether|modprobe|volum" | tail -12 | cut -c1-170'
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'ls /etc/upstart 2>/dev/null | grep -i -E "usb|volum|mtp|net" | head -12; ls /etc/init.d 2>/dev/null | grep -i -E "usb|volum" | head'
