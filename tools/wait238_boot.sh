cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
up=0
for i in $(seq 1 90); do
  if timeout 10 ssh $KEY -o ConnectTimeout=5 -o BatchMode=yes -p 2222 root@127.0.0.1 'echo SSH_OK' 2>/dev/null | grep -q SSH_OK; then
    echo "SSH_UP after $((i*5))s"
    up=1
    break
  fi
  sleep 5
done
echo "up=$up"
echo "=== SERIAL TAIL ==="
tail -12 machines/pw186/pw186.serial.log 2>/dev/null | tr -d "\r"
if [ "$up" = "1" ]; then
  echo "=== GUEST INFO ==="
  timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'uname -a; echo VER=$(cat /etc/version.txt 2>/dev/null || cat /etc/version 2>/dev/null); hostname; uptime; cat /sys/class/power_supply/*/capacity 2>/dev/null | head -1; df -h /mnt/us | tail -1; ls /mnt/us | head -10'
fi
