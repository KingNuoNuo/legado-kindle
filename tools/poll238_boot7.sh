cd /home/jinyu/eink-emulator
for i in $(seq 1 7); do
  sleep 20
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 160)
  echo "poll$i $(date '+%T') text=[$txt]"
  if echo "$txt" | grep -q -i -E 'Welcome to Kindle|Register your Kindle|Search Kindle|Library'; then echo "HOME_READY"; break; fi
done
echo "== guest log tail =="
timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; grep -E "frameworkStarted|appStarted|KPPMainApp" /var/log/messages | tail -4; tail -3 /var/log/messages' 2>&1 | tail -9
echo "== service =="
systemctl is-active eink-pw186.service