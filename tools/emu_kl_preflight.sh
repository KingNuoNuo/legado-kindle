cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 40 ssh $KEY -o ConnectTimeout=6 -p 2222 root@127.0.0.1 '
echo "--- names (hex) ---"
for f in /mnt/us/documents/*.sh; do printf "%s  " "$f"; done; echo
ls /mnt/us/documents | grep -i "sh$" | od -An -tx1 | head -6
echo "--- bin ---"
ls -la /mnt/us/kindle-legado/bin/kindlehf | head -12
echo "--- preflight ---"
sh /mnt/us/kindle-legado/preflight.sh 2>&1 | head -20
echo "preflight_rc=$?"
echo "--- state ---"
echo "powerd=$(lipc-get-prop com.lab126.powerd state 2>&1)"; initctl status lab126_gui 2>&1 | head -1; initctl status framework_setup 2>&1 | head -1; pidof volumd; echo "usb=$(sh /mnt/us/kindle-legado/bin/usb-state.sh --storage-safe 2>&1)"
' 2>&1 | head -60
