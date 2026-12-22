cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== scp to guest ==="
time scp -O -q $KEY -P 2222 /home/jinyu/kl071.tar.gz root@127.0.0.1:/mnt/us/kl071.tar.gz
echo "scp_rc=$?"
echo "=== extract in guest ==="
timeout 240 ssh $KEY -p 2222 root@127.0.0.1 'cd /mnt/us && ls -la kl071.tar.gz && tar xzf kl071.tar.gz && echo TAR_OK; rm -f kl071.tar.gz; chmod +x documents/*.sh kindle-legado/*.sh kindle-legado/bin/*.sh kindle-legado/bin/kindlehf/* kindle-legado/bin/kindlepw2/* 2>/dev/null; echo "--- verify ---"; cat kindle-legado/VERSION; echo; ls -la kindle-legado | head -15; echo "--- docs ---"; ls -la documents/*.sh | head; echo "--- ext ---"; ls -la extensions/kindle-legado; echo "--- fonts ---"; ls -la fonts | head -10; echo "--- df ---"; df -h /mnt/us | tail -1'
