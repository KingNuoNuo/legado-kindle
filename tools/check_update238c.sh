echo "== drop-in tuning =="
systemctl cat eink-pw186.service | grep -E 'CPUAffinity|Nice|ExecStartPre=' | head -6
echo "== governor =="
for c in 0 4 5 6 7; do printf "cpu%s=%s/%sMHz\n" "$c" "$(cat /sys/devices/system/cpu/cpu$c/cpufreq/scaling_governor)" "$(( $(cat /sys/devices/system/cpu/cpu$c/cpufreq/scaling_cur_freq)/1000 ))"; done
PID=$(systemctl show eink-pw186.service -p MainPID --value)
echo "== qemu threads =="
ps -L -o tid,psr,pcpu,ni,stat,comm -p $PID | head -8
echo "== update summary =="
grep -E 'Start-Date|Upgrade:|Install:|Remove:' /var/log/apt/history.log | tail -12