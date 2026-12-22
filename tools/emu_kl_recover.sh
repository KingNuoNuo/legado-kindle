cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== messages framework events ==="
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'grep -a -E "0841[2-5][0-9]|0842[0-5][0-9]" /var/log/messages | grep -i -E "framework|lab126_gui|stopping|starting|init:" | head -25 | cut -c1-170'
echo "=== try recover ==="
timeout 30 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'KL_CORE_USB_TEST_SYS=/tmp/klfake sh /mnt/us/kindle-legado/start.sh --recover 2>&1 | tail -5; echo "rc=$?"'
sleep 8
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'for j in lab126_gui framework pillow; do echo "$j: $(initctl status $j 2>&1 | head -1)"; done; ps -ef | grep -E "kindle|power-ready" | grep -v grep | cut -c1-100 | head -5'
