cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
date
for j in x lab126_gui pillow framework; do echo "$j: $(initctl status $j 2>&1 | head -1)"; done
echo "kpp=$(pidof KPPMainApp) pillowd=$(pidof pillowd)"
echo "--- pillow.err ---"; tail -8 /tmp/pillow.err 2>/dev/null | cut -c1-180
echo "--- messages pillow/gui 0904-0906 ---"; grep -a -E "090[4-9]" /var/log/messages | grep -i -E "pillow|lab126_gui|KPPMainApp.*(crash|error|exit)" | tail -12 | cut -c1-190
'
