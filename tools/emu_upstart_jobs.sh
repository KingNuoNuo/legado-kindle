cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
for j in lab126_gui framework pillow; do echo "=== $j ==="; head -20 /etc/upstart/$j 2>/dev/null || head -20 /etc/upstart/$j.conf 2>/dev/null; done
echo "=== initctl list grep ==="; initctl list | grep -E "^(lab126|framework|pillow|winmgr|X|x )" | head -12
'
