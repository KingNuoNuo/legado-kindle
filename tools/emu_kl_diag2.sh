cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "gui=$(initctl status lab126_gui 2>&1 | head -1)"
echo "fw=$(initctl status framework 2>&1 | head -1)"
echo "kpp=$(pidof KPPMainApp)"
echo "--- ps all sh/kindle ---"; ps -ef | grep -E "kindle|session|reader" | grep -v grep | cut -c1-110 | head -8
echo "--- messages 08:41-08:42 ---"; grep -a -E "08:4[12]:" /var/log/messages | grep -i -E "framework|lab126|kindle|gui|pillow|appmgrd|restart" | tail -20 | cut -c1-190
'
