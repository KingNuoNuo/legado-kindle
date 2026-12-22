cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
for i in $(seq 1 24); do
  if timeout 8 ssh $KEY -o ConnectTimeout=4 -o BatchMode=yes -p 2223 root@127.0.0.1 'echo UP' 2>/dev/null | grep -q UP; then echo "SSH_UP at $((i*10))s"; break; fi
  sleep 10
done
timeout 15 ssh $KEY -o ConnectTimeout=6 -p 2223 root@127.0.0.1 'uptime; echo "gui=$(initctl status lab126_gui 2>&1 | head -1)"; echo "fw=$(initctl status framework 2>&1 | head -1)"; echo "fws=$(initctl status framework_setup 2>&1 | head -1)"; echo kpp=$(pidof KPPMainApp)' 2>&1 | head -8
