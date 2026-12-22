cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- tools ---"; which rmmod modprobe insmod 2>/dev/null
echo "--- g_ether ---"; ls -la /sys/module/g_ether/ 2>/dev/null | head; cat /sys/module/g_ether/refcnt 2>/dev/null; echo
echo "--- gadget drivers ---"; ls /sys/bus/platform/drivers | grep -i -E "udc|gadget|usb|mtu|musb" | head
echo "--- udc soft_connect ---"; ls -la /sys/class/udc/11211000.usb/soft_connect; cat /sys/class/udc/11211000.usb/soft_connect | od -c | head -2
echo "--- usb gadget dir ---"; ls /sys/class/udc/11211000.usb/ | head -20
echo "--- module params ---"; ls /sys/module/g_ether/parameters 2>/dev/null; for p in /sys/module/g_ether/parameters/*; do echo "$(basename $p)=$(cat $p 2>/dev/null)"; done
' 2>&1 | head -50
