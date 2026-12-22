cd /home/jinyu/eink-emulator
echo "start_marker=$(date '+%T')"
echo "== serial initial =="
tail -3 machines/pw186/pw186.serial.log 2>/dev/null | tr -d '\r'
for i in $(seq 1 10); do
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 200)
  up=$(timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cut -d" " -f1 /proc/uptime' 2>/dev/null)
  ms=$(grep -a -E 'framework:starting|KPP' machines/pw186/pw186.serial.log 2>/dev/null | tail -1 | tr -d '\r')
  echo "poll$i time=$(date '+%T') guest=$up text=[$txt] last=[$ms]"
  if echo "$txt" | grep -q -i -E 'Kindle|Library|Home|Register'; then echo "UI_READY"; break; fi
  sleep 18
done
echo "== serial tail =="
tail -4 machines/pw186/pw186.serial.log 2>/dev/null | tr -d '\r'