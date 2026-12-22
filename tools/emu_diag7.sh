cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'grep -a -E "init.exe|lab126_gui|pillow" /var/log/messages | grep -E "09:0[0-9]|08:5[5-9]" | grep -v -i "lipc-get-prop\|pillowLauncher\|LIPC access" | tail -25 | cut -c1-190'
