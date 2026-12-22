cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
for j in x lab126_gui pillow framework framework_setup; do echo "$j: $(initctl status $j 2>&1 | head -1)"; done
echo "kpp=$(pidof KPPMainApp) java=$(pidof java)"
ps -ef | grep -E "Xorg|awesome|pillowd|java|KPPMainApp" | grep -v grep | cut -c1-100 | head -8
echo "--- fw tool usage ---"
/mnt/us/kindle-legado/bin/kindlehf/framework-session 2>&1 | head -12
echo "rc=$?"
'
