cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- messages 0849-0850 ---"
grep -a -E "084[89][0-9][0-9]|0850[0-9][0-9]" /var/log/messages | grep -i -E "lab126_gui|framework|KPPMainApp|pillow|x |stop|exit|restart|crash|signal" | grep -v -i "lipc\|platformmetrics" | tail -25 | cut -c1-180
'
