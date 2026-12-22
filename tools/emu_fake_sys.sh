cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
mkdir -p /tmp/klfake/class/udc/11211000.usb
echo "not attached" > /tmp/klfake/class/udc/11211000.usb/state
echo "with fake sys: $(KL_CORE_USB_TEST_SYS=/tmp/klfake sh /mnt/us/kindle-legado/bin/usb-state.sh --storage-safe)"
echo "path: $(KL_CORE_USB_TEST_SYS=/tmp/klfake sh /mnt/us/kindle-legado/bin/usb-state.sh --path)"
echo "local: $(sh /mnt/us/kindle-legado/bin/usb-state.sh --local-storage; echo rc=$?)"
echo "--- gui ---"; initctl status lab126_gui | head -1; initctl status framework | head -1
'
