#!/bin/bash
echo "== set performance governor (live) =="
for c in /sys/devices/system/cpu/cpu[0-9]/cpufreq/scaling_governor; do echo performance > $c 2>/dev/null || true; done
echo "governors: $(for c in 0 4 5 6 7; do printf 'cpu%s=%s/%s ' "$c" "$(cat /sys/devices/system/cpu/cpu$c/cpufreq/scaling_governor 2>/dev/null)" "$(cat /sys/devices/system/cpu/cpu$c/cpufreq/scaling_cur_freq 2>/dev/null)"; done)"
mkdir -p /etc/systemd/system/eink-pw186.service.d
cat > /etc/systemd/system/eink-pw186.service.d/performance.conf <<'EOF'
[Service]
CPUAffinity=4-7
Nice=-5
ExecStartPre=+/bin/sh -c 'for c in 4 5 6 7; do echo performance > /sys/devices/system/cpu/cpu$c/cpufreq/scaling_governor 2>/dev/null || true; done'
EOF
systemctl daemon-reload
PID=$(systemctl show eink-pw186.service -p MainPID --value)
echo "PID=$PID"
systemctl set-property eink-pw186.service CPUAffinity=4-7 Nice=-5 2>&1 || true
taskset -a -pc 4-7 $PID 2>&1 | tail -2
sleep 3
echo "== threads after tuning =="
ps -L -o pid,tid,psr,pcpu,ni,stat,comm -p $PID | head -10
echo "== freqs =="
for c in 4 5 6 7; do printf 'cpu%s %sMHz/%sMHz\n' "$c" "$(( $(cat /sys/devices/system/cpu/cpu$c/cpufreq/scaling_cur_freq 2>/dev/null)/1000 ))" "$(( $(cat /sys/devices/system/cpu/cpu$c/cpufreq/cpuinfo_max_freq 2>/dev/null)/1000 ))"; done
echo "== service =="; systemctl is-active eink-pw186.service; systemctl show eink-pw186.service -p CPUAffinity -p Nice --value | head -4