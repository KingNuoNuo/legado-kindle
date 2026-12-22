cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "udc list: $(ls /sys/class/udc 2>/dev/null)"
echo "state: [$(cat /sys/class/udc/11211000.usb/state 2>/dev/null)]"
grep " /mnt/us " /proc/mounts
sh -x /mnt/us/kindle-legado/bin/usb-state.sh --storage-safe 2>&1 | tail -40
' 2>&1 | head -60
