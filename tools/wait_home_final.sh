cd /home/jinyu/eink-emulator
for i in $(seq 1 8); do
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-final.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-final.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 300)
  echo "poll$i guest=$(timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cut -d" " -f1 /proc/uptime' 2>/dev/null) text=[$txt]"
  if echo "$txt" | grep -q -i -E 'Kindle|Library|Home|Register|Reading|Store|Search'; then echo "UI_READY"; break; fi
  sleep 25
done
echo "== serial =="
grep -a -E 'framework:starting|KPP' machines/pw186/pw186.serial.log | tail -5