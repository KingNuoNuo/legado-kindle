cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
state=""
for i in $(seq 1 50); do
  out=$(timeout 12 ssh $KEY -o ConnectTimeout=5 -p 2222 root@127.0.0.1 'echo OP=$(ps 2>/dev/null | grep "[o]pkg install" | wc -l) JAVA=$(pidof java 2>/dev/null | wc -w)' 2>/dev/null | tr -d "\r\n")
  echo "[$((i*10))s] $out"
  case "$out" in
    *"JAVA="*)
      jv=$(echo "$out" | sed -n "s/.*JAVA=\([0-9]*\).*/\1/p")
      if [ "$jv" != "0" ] && [ -n "$jv" ]; then state="ready"; break; fi
      ;;
  esac
  sleep 10
done
echo "state=$state"
echo "=== SERIAL HOME ==="
grep -a -E "Showing KPP|booklet|framework:starting|opkg" machines/pw186/pw186.serial.log | tail -8 | tr -d "\r"
echo "=== GUEST ==="
timeout 15 ssh $KEY -p 2222 root@127.0.0.1 'uptime; ps -ef 2>/dev/null | grep -E "java|opkg|pillowd|awesome" | grep -v grep | cut -c1-110 | head -8'
