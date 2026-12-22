cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "before: $(cat /sys/class/udc/11211000.usb/state) mod=$(grep -c "^g_ether " /proc/modules)"
rmmod g_ether 2>&1
for i in 1 2 3 4 5 6 7 8; do
  sleep 1
  echo "t+$i: state=$(cat /sys/class/udc/11211000.usb/state 2>/dev/null) mod=$(grep -c "^g_ether " /proc/modules) usb0=$(ls /sys/class/net 2>/dev/null | grep -c usb0)"
done
echo "--- dmesg ---"; dmesg | tail -8
' 2>&1 | head -30
