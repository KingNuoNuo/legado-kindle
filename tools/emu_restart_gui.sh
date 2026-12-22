cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 40 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
initctl start x 2>&1 | head -2; sleep 2
echo "x: $(initctl status x | head -1)"
initctl start lab126_gui 2>&1 | head -2; sleep 3
echo "lab126_gui: $(initctl status lab126_gui | head -1)"
echo "pillow: $(initctl status pillow | head -1)"
initctl start framework 2>&1 | head -2; sleep 2
echo "framework: $(initctl status framework | head -1)"
ps -ef | grep -E "Xorg|awesome|pillowd|java|KPPMainApp" | grep -v grep | cut -c1-100 | head -8
'
