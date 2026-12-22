cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
echo "=== disconnect USB gadget via wifi ssh ==="
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "before: state=$(cat /sys/class/udc/11211000.usb/state 2>/dev/null) soft=[$(cat /sys/class/udc/11211000.usb/soft_connect 2>/dev/null)]"
echo disconnect > /sys/class/udc/11211000.usb/soft_connect 2>&1; echo "write_rc=$?"
sleep 1
echo "after: state=$(cat /sys/class/udc/11211000.usb/state 2>/dev/null)"
echo "usb0=$(ip -4 addr show usb0 2>/dev/null | grep inet | head -1)"
echo "safe=$(sh /mnt/us/kindle-legado/bin/usb-state.sh --storage-safe); rc=$?"
echo "preflight:"; sh /mnt/us/kindle-legado/preflight.sh; echo "pf_rc=$?"
' 2>&1 | head -30
