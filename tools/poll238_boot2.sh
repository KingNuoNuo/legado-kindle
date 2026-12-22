cd /home/jinyu/eink-emulator
for i in $(seq 1 12); do
  sleep 18
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 180)
  up=$(timeout 5 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cut -d" " -f1 /proc/uptime' 2>/dev/null)
  ms=$(grep -a -E 'framework:starting|KPP Progress|fs99|sys99' machines/pw186/pw186.serial.log 2>/dev/null | tail -1 | tr -d '\r')
  echo "poll$i time=$(date '+%T') guest=$up text=[$txt] last=[$ms]"
  if echo "$txt" | grep -q -i -E 'Welcome to Kindle|Register your Kindle|Search Kindle|Library'; then echo "HOME_READY"; break; fi
done
echo "== serial tail =="
tail -5 machines/pw186/pw186.serial.log 2>/dev/null | tr -d '\r'
echo "== service =="
systemctl is-active eink-pw186.service