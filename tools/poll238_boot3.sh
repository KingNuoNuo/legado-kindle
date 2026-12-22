cd /home/jinyu/eink-emulator
for i in $(seq 1 14); do
  sleep 18
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 140)
  ms=$(grep -a -E 'framework:starting|Showing KPP|opkg-installed' machines/pw186/pw186.serial.log 2>/dev/null | tail -1 | tr -d '\r')
  echo "poll$i time=$(date '+%T') text=[$txt] last=[$ms]"
  if echo "$txt" | grep -q -i -E 'Welcome to Kindle|Register your Kindle|Search Kindle|Library'; then echo "HOME_READY"; break; fi
done
echo "== serial tail =="
tail -4 machines/pw186/pw186.serial.log 2>/dev/null | tr -d '\r'
echo "== guest check =="
timeout 6 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cut -d" " -f1 /proc/uptime; ls -la /var/local/eink-addons 2>&1 | head -5; tail -3 /var/log/messages' 2>&1 | tail -8
echo "== host load =="
uptime; systemctl is-active eink-pw186.service