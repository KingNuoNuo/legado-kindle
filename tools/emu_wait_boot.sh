cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
for i in $(seq 1 30); do
  if timeout 8 ssh $KEY -o ConnectTimeout=4 -o BatchMode=yes -p 2223 root@127.0.0.1 'echo UP' 2>/dev/null | grep -q UP; then echo "SSH_UP at $((i*10))s"; break; fi
  sleep 10
done
echo "=== serial ==="; tail -2 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-140
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'echo UP; uptime; cat /sys/class/udc/11211000.usb/state; lipc-get-prop com.lab126.powerd state; initctl status lab126_gui | head -1; initctl status framework_setup | head -1; pidof volumd; ps -ef | grep -E "mesquite|java|weread" | grep -v grep | cut -c1-90 | head -5' 2>&1 | head -20
