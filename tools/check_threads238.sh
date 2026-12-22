PID=$(systemctl show eink-pw186.service -p MainPID --value)
echo "MainPID=$PID"
echo "== qemu threads =="
ps -L -o pid,tid,psr,pcpu,stat,comm -p $PID | head -12
echo "== cpu topology/freq =="
for c in /sys/devices/system/cpu/cpu[0-9]; do n=$(basename $c); printf "%s max=%s cur=%s\n" "$n" "$(cat $c/cpufreq/cpuinfo_max_freq 2>/dev/null)" "$(cat $c/cpufreq/scaling_cur_freq 2>/dev/null)"; done
echo "== serial now =="
cd /home/jinyu/eink-emulator
grep -a -E 'framework:starting|Showing KPP|opkg' machines/pw186/pw186.serial.log | tail -4 | tr -d '\r'
tail -3 machines/pw186/pw186.serial.log | tr -d '\r'
date '+%T'