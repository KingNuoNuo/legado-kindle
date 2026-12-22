cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
/usr/bin/kdb 2>&1 | head -12; echo "rc=$?"
echo "--- kdb files ---"; ls -la /var/local/system/kdb* /var/local/kdb* /etc/kdb* 2>/dev/null | head -10
echo "--- find kdb dbs ---"; ls -la /mnt/us/system 2>/dev/null | head -15
'
