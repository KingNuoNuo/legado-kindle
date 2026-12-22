cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 30 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "=== preflight with fake sys ==="
KL_CORE_USB_TEST_SYS=/tmp/klfake sh /mnt/us/kindle-legado/preflight.sh; echo "pf_rc=$?"
echo "=== gui/framework ==="; initctl status lab126_gui | head -1; initctl status framework | head -1
echo "=== powerd ==="; lipc-get-prop com.lab126.powerd state
'
