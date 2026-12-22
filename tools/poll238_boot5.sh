cd /home/jinyu/eink-emulator
for i in $(seq 1 9); do
  sleep 22
  python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
  txt=$(tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 130)
  info=$(timeout 5 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'printf "up=%s pkgs=%s opkg=%s" "$(cut -d\" \" -f1 /proc/uptime)" "$([ -f /var/local/eink-addons/opkg-packages-installed ] && echo yes || echo no)" "$(tr \"\0\" \" \" < /proc/$(pgrep -f "opkg install" | head -1 2>/dev/null)/cmdline 2>/dev/null)"' 2>/dev/null)
  echo "poll$i $(date '+%T') $info text=[$txt]"
  if echo "$txt" | grep -q -i -E 'Welcome to Kindle|Register your Kindle|Search Kindle|Library'; then echo "HOME_READY"; break; fi
done
echo "== serial milestones =="
grep -a -E 'framework:starting|Showing KPP' machines/pw186/pw186.serial.log | tail -3 | tr -d '\r'