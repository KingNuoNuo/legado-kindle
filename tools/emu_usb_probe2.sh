cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== wifi ssh 2223 ==="
timeout 15 ssh $KEY -o ConnectTimeout=5 -p 2223 root@127.0.0.1 'echo WIFI_SSH_OK; ip -4 addr show | grep -E "inet " | head -5' 2>&1 | head -8
echo "=== udc dir ==="
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'ls /sys/class/udc/11211000.usb/ | tr "\n" " "; echo; echo "soft_connect=$(cat /sys/class/udc/11211000.usb/soft_connect 2>/dev/null)"; echo "--- configfs ---"; ls /sys/kernel/config/usb_gadget 2>/dev/null; for g in /sys/kernel/config/usb_gadget/*; do [ -d "$g" ] && echo "g=$g UDC=[$(cat $g/UDC 2>/dev/null)]"; done; echo "--- modules ---"; lsmod 2>/dev/null | grep -E "g_ether|usb_f|libcomposite|mtu3" | head; echo "--- ifconfig ---"; ip -4 addr show | grep -E "^[0-9]+:|inet " | head -10'
