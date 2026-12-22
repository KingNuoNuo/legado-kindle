cd /home/jinyu/eink-emulator
echo "== time/service =="; date '+%F %T %Z'; systemctl is-active eink-pw186.service; systemctl is-enabled eink-pw186.service
echo "== host load/cpu =="; uptime; for c in 0 4 5 6 7; do printf "cpu%s governor=%s cur=%s max=%s\n" "$c" "$(cat /sys/devices/system/cpu/cpu$c/cpufreq/scaling_governor 2>/dev/null)" "$(cat /sys/devices/system/cpu/cpu$c/cpufreq/scaling_cur_freq 2>/dev/null)" "$(cat /sys/devices/system/cpu/cpu$c/cpufreq/cpuinfo_max_freq 2>/dev/null)"; done
PID=$(systemctl show eink-pw186.service -p MainPID --value); echo "MainPID=$PID"; ps -L -o tid,psr,pcpu,stat,comm -p $PID | head -10
echo "== screenshot OCR =="
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 400; echo
echo "== serial framework/freeze =="
echo "starts=$(grep -a -c 'framework:starting' machines/pw186/pw186.serial.log)"; grep -a -E 'framework:starting|KPP Progress' machines/pw186/pw186.serial.log | tail -4 | tr -d '\r'
echo "== guest state =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; echo MSG:; grep -a -E "framework:starting|FREEZE DETECTED|KILLING PROCESS|appStarted|frameworkStarted" /var/log/messages | tail -8; echo LAST:; tail -3 /var/log/messages; echo LOAD:; cat /proc/loadavg' 2>&1 | tail -18