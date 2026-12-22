cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 '
R=/var/local/kindle-legado/runs/20261222-084132-14852
for f in $R/power-route.*; do echo "== $(basename $f) =="; head -c 300 "$f" 2>/dev/null | tr "\0" " "; echo; done
echo "--- power-session log? ---"; ls -la /var/local/kindle-legado/power-routes 2>/dev/null; for f in /var/local/kindle-legado/power-routes/*; do echo "== $f"; head -c 200 "$f"; echo; done
'
