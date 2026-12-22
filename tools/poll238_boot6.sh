cd /home/jinyu/eink-emulator
echo "== guest addons =="
timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cut -d" " -f1 /proc/uptime; ls -la /var/local/eink-addons | head -8; grep -a -E "opkg|framework" /var/log/messages | tail -3' 2>&1 | tail -10
for i in $(seq 1 8); do
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 140)
  ms=$(grep -a -E 'framework:starting|Showing KPP' machines/pw186/pw186.serial.log 2>/dev/null | tail -1 | tr -d '\r')
  echo "poll$i $(date '+%T') text=[$txt] last=[$ms]"
  if echo "$txt" | grep -q -i -E 'Welcome to Kindle|Register your Kindle|Search Kindle|Library'; then echo "HOME_READY"; break; fi
  sleep 20
done
echo "== serial tail =="
tail -6 machines/pw186/pw186.serial.log | tr -d '\r'