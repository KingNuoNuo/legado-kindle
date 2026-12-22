cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
jpid=""
for i in $(seq 1 60); do
  jpid=$(timeout 12 ssh $KEY -o ConnectTimeout=5 -p 2222 root@127.0.0.1 'pidof java 2>/dev/null' 2>/dev/null | tr -d "\r\n")
  if [ -n "$jpid" ]; then echo "JAVA_UP pid=$jpid after $((i*5))s"; break; fi
  sleep 5
done
echo "jpid=$jpid"
sleep 8
echo "=== SERIAL HOME LINES ==="
grep -a -E "Showing KPP|booklet|home|framework" machines/pw186/pw186.serial.log | tail -10 | tr -d "\r"
echo "=== SERIAL TAIL ==="
tail -5 machines/pw186/pw186.serial.log | tr -d "\r"
echo "=== GUEST ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'ps -ef 2>/dev/null | grep -E "java|Xorg|awesome|pillowd" | grep -v grep | cut -c1-120 | head -6; uptime; ls /mnt/us'
echo "=== SERVICE ==="; systemctl is-active eink-pw186.service
