cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
for i in $(seq 1 26); do
  out=$(timeout 10 ssh $KEY -o ConnectTimeout=5 -o BatchMode=yes -p 2223 root@127.0.0.1 'echo "$(initctl status framework_setup 2>&1 | head -1) | kpp=$(pidof KPPMainApp)"' 2>/dev/null | tr -d "\r")
  echo "[$((i*10))s] $out"
  case "$out" in
    *"framework_setup stop/waiting"*) if echo "$out" | grep -q "kpp=[0-9]"; then echo READY; break; fi ;;
  esac
  sleep 10
done
echo "=== serial ==="; tail -3 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-150
