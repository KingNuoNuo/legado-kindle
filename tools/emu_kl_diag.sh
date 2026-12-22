cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "=== private dir ==="; ls -la /var/local/kindle-legado 2>/dev/null | head -20
echo "=== runs ==="; ls -laR /var/local/kindle-legado/runs 2>/dev/null | head -30
echo "=== launch.log (full tail 80) ==="; tail -80 /var/local/kindle-legado/launch.log 2>/dev/null | cut -c1-200
echo "=== messages grep ==="; grep -i -E "kindle-legado|kindle_session|KL_" /var/log/messages 2>/dev/null | tail -15 | cut -c1-190
echo "=== ps ==="; ps -ef | grep -E "lua|kindle|power" | grep -v grep | cut -c1-110 | head -8
echo "=== fw ==="; initctl status framework | head -1; initctl status lab126_gui | head -1
'
