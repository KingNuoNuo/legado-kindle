cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== SERVICE ==="; systemctl is-active eink-pw186.service; systemctl show eink-pw186.service -p MainPID --value
echo "=== GUEST ==="
timeout 20 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 'echo VER=$(cat /etc/version.txt 2>/dev/null | cut -c1-80); uptime; df -h /mnt/us | tail -1; echo ---; ls -la /mnt/us | head -30; echo ---; ls -la /mnt/us/kindle-legado 2>/dev/null | head -20; echo ---; cat /mnt/us/kindle-legado/VERSION 2>/dev/null; echo ---; ls /mnt/us/documents 2>/dev/null | head; echo ---; ls /mnt/us/extensions 2>/dev/null | head; echo ---; ls /mnt/us/fonts 2>/dev/null | head; echo ---; ps -ef | grep -E "kindle-legado|legado|reader.lua" | grep -v grep | cut -c1-120 | head -5' 2>&1 | head -60
