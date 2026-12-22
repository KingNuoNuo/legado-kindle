cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 25 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'grep -a -E "084[12]" /var/log/messages | grep -i -E "framework|lab126_gui|pillow|initctl|upstart|starting|stopping|Starting|Stopping|failed|error" | grep -v -i "KPP\|weblab\|lipc.*error" | tail -40 | cut -c1-180'
