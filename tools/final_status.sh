cd /home/jinyu/eink-emulator
echo "== systemd =="
systemctl is-enabled eink-pw186.service; systemctl is-active eink-pw186.service
systemctl show eink-pw186.service -p MainPID -p ActiveEnterTimestamp --value | head -3
echo "== listeners =="
ss -ltn | grep -E ':5900|:2222|:2223'
echo "== machines =="
export PATH=/usr/local/bin:$PATH
./eink list 2>&1 | head -6
echo "== guest ver =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /etc/version.txt; cat /proc/uptime' 2>&1 | tail -3