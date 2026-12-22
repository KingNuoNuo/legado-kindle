cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== X WINDOWS ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'export DISPLAY=:0; (which xwininfo wmctrl xprop xdotool 2>/dev/null); xwininfo -root -tree 2>/dev/null | head -25'
echo "=== KPPMainApp RECENT ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'grep -a "KPPMainApp" /var/log/messages | grep -i -E "dialog|modal|error|fail|warn|popup|alert|unregistered|register|sign|wifi|network" | tail -15 | cut -c1-200'
echo "=== MESSAGES TAIL ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'tail -6 /var/log/messages | cut -c1-190'
