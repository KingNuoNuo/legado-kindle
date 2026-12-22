cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 '
echo "--- mounts ---"; grep " /mnt/us " /proc/mounts
echo "--- gadget ---"; ls -d /sys/devices/platform/*/gadget /sys/devices/platform/*/gadget/* 2>/dev/null | head -20
for f in /sys/devices/platform/*/gadget/connected /sys/class/udc/*/state; do [ -f "$f" ] && echo "$f = $(cat $f)"; done
echo "--- luns ---"; for f in /sys/devices/platform/*/gadget/gadget-lun*/file /sys/devices/platform/*/gadget/lun*/file; do [ -f "$f" ] && echo "$f = [$(cat $f)]"; done
echo "--- usb-state ---"; sh /mnt/us/kindle-legado/bin/usb-state.sh --local-storage; echo "local=$?"; sh /mnt/us/kindle-legado/bin/usb-state.sh --storage-safe; echo "safe=$?"; sh /mnt/us/kindle-legado/bin/usb-state.sh; echo "path_rc=$?"
echo "--- udc ---"; ls /sys/class/udc 2>/dev/null
echo "--- usb-state script path ---"; head -3 /mnt/us/kindle-legado/bin/usb-state.sh
' 2>&1 | head -60
