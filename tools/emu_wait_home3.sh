cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
for i in $(seq 1 28); do
  out=$(timeout 8 ssh $KEY -o ConnectTimeout=4 -o BatchMode=yes -p 2223 root@127.0.0.1 'echo "$(initctl status framework_setup 2>&1 | head -1) | kpp=$(pidof KPPMainApp) | gui=$(initctl status lab126_gui 2>&1 | head -1)"' 2>/dev/null | tr -d "\r")
  echo "[$((i*10))s] $out"
  case "$out" in *"framework_setup stop/waiting"*) if echo "$out" | grep -q "kpp=[0-9]"; then echo READY; break; fi ;; esac
  sleep 10
done
