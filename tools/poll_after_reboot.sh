cd /home/jinyu/eink-emulator
for i in $(seq 1 8); do
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 240)
  up=$(timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cut -d" " -f1 /proc/uptime' 2>/dev/null)
  echo "poll$i guest=$up text=[$txt]"
  if echo "$txt" | grep -q -i -E 'Kindle|Library|Home|Register'; then echo "UI_READY"; break; fi
  sleep 20
done
echo "== serial milestones =="
grep -a -E 'framework:starting|KPP|frameworkStarted' machines/pw186/pw186.serial.log | tail -5
tail -3 machines/pw186/pw186.serial.log | tr -d '\r'