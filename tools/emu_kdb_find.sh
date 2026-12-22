cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
grep -rl "com.isword.legado.power\|legadoUsbConfiguredDisabled" /var/local /etc /tmp /var/run 2>/dev/null | grep -v kindle-legado | head -10
echo "--- kdb files ---"; ls -la /etc/kdb.src 2>/dev/null | head; ls -la /var/local/system 2>/dev/null | head -15
echo "--- running power route helper? ---"; ps -ef | grep -E "power-ready|power-session|legado" | grep -v grep | cut -c1-100 | head -5
'
