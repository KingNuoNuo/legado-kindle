cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
for j in x lab126_gui pillow framework framework_setup; do echo "$j: $(initctl status $j 2>&1 | head -1)"; done
echo "--- ps ---"; ps -ef | grep -E "java|KPPMainApp|pillowd|Xorg|awesome|kindle|power-ready" | grep -v grep | cut -c1-110 | head -10
echo "--- serial tail ---"; tail -3 /var/log/messages | cut -c1-170
'
