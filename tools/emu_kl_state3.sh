cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
echo "--- run dir files ---"; ls -la /var/local/kindle-legado/runs/active 2>/dev/null; echo; ls -la /var/local/kindle-legado/runs/20261222-084132-14852 2>/dev/null | tail -12
echo "--- init states ---"; for j in lab126_gui framework framework_setup pillow appmgrd; do echo "$j: $(initctl status $j 2>&1 | head -1)"; done
echo "--- ps ---"; ps -ef | grep -E "kindle|session|power|reader|fb-session|framework-session" | grep -v grep | cut -c1-120 | head -12
echo "--- messages around 0842 ---"; grep -a -E "0842[0-9][0-9]" /var/log/messages | grep -i -E "framework|lab126|gui|kindle|stop|start|restore" | head -20 | cut -c1-180
'
