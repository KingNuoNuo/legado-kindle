cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== host ports ==="; ss -ltn 2>/dev/null | grep -E "2222|2223" | head -4
echo "=== 2223 ==="; timeout 12 ssh $KEY -o ConnectTimeout=5 -p 2223 root@127.0.0.1 'echo ALIVE_2223; cat /sys/class/udc/11211000.usb/state 2>&1; grep -c "^g_ether " /proc/modules; ls /sys/class/net' 2>&1 | head -12
echo "=== 2222 ==="; timeout 12 ssh $KEY -o ConnectTimeout=5 -p 2222 root@127.0.0.1 'echo ALIVE_2222' 2>&1 | head -4
echo "=== serial tail ==="; tail -5 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-160
