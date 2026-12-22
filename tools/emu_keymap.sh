cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- kdb tool ---"; which kdb 2>/dev/null; ls -la /usr/bin/kdb* /usr/sbin/kdb* 2>/dev/null | head -5
echo "--- keymap grep ---"; grep -a -n -E "isword|legado|com\.lab126\.blanket|com\.lab126\.kaf|usbConfigured|usbUnconfigured" /var/local/system/current.keymap 2>/dev/null | head -20
echo "--- keymap head ---"; head -c 300 /var/local/system/current.keymap | od -c | head -12
echo "--- stat ---"; ls -la /var/local/system/current.keymap*
'
