cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
R=/var/local/kindle-legado/runs/20261222-084132-14852
echo "--- active/session ---"; cat /var/local/kindle-legado/runs/active/session 2>/dev/null; echo
echo "--- run files ---"; ls -la $R | tail -30
echo "--- content of small files ---"; for f in $R/session $R/recover.request $R/restore.ui.done $R/warm.entry $R/warm.request $R/usb.before; do [ -f "$f" ] && echo "$(basename $f): [$(cat $f 2>/dev/null | head -c 200)]"; done
echo "--- power-ready cmdline ---"; tr "\0" " " < /proc/15268/cmdline; echo
echo "--- runtime dir ---"; ls -la /var/run/kindle-legado-runtime 2>/dev/null | head -12
'
