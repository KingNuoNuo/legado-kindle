cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- main process / segfault lines ---"; grep -a -E "main process|segfault|SIGSEGV|core dumped|pillowd|pillow_launch" /var/log/messages | tail -15 | cut -c1-200
echo "--- pillow job script ---"; sed -n "1,60p" /etc/upstart/pillow | grep -n -E "exec|script|pillow|respawn|stop" | head -20
echo "--- try start pillow ---"; initctl start pillow 2>&1 | head -2; sleep 3; echo "pillow: $(initctl status pillow | head -1)"; echo "pillowd=$(pidof pillowd)"; ls -la /tmp/pillow.err 2>/dev/null; tail -5 /tmp/pillow.err 2>/dev/null
'
