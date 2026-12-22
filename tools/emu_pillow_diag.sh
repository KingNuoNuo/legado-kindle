cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- pillowd lines ---"; grep -a -i "pillow" /var/log/messages | tail -20 | cut -c1-200
echo "--- pillow.err ---"; ls -la /tmp/pillow.err 2>/dev/null; tail -20 /tmp/pillow.err 2>/dev/null | cut -c1-200
echo "--- ps ---"; ps -ef | grep -E "pillow|winmgr|awesome|Xorg" | grep -v grep | cut -c1-110 | head -8
'
