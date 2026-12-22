cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'ls -la /var/local/system 2>/dev/null | head -20; echo ---; ls -la /var/local/kdb /var/local/system/kdb /var/local/KDB* 2>/dev/null | head; echo ---; find /var/local -maxdepth 2 -iname "*kdb*" 2>/dev/null | head -10; echo ---; find /tmp /var/run -maxdepth 2 -iname "*kdb*" 2>/dev/null | head -10'
