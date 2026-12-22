#!/bin/bash
PID=$(systemctl show eink-pw186.service -p MainPID --value)
for t in /proc/$PID/task/*; do renice -n -5 -p $(basename "$t") >/dev/null 2>&1 || true; done
echo "== threads =="
ps -L -o tid,psr,pcpu,ni,stat,comm -p $PID | head -9
echo "== service/cat dropin =="
systemctl is-active eink-pw186.service
systemctl cat eink-pw186.service | grep -E 'CPUAffinity|Nice|ExecStartPre|ExecStart=' | head -8
cd /home/jinyu/eink-emulator
echo "== qmp =="; python3 scripts/eink-qmp.py --machine pw186 status 2>&1 | head -4
python3 scripts/eink-qmp.py --machine pw186 screendump /home/jinyu/pw186-now.ppm >/dev/null 2>&1
echo "== OCR =="; tesseract /home/jinyu/pw186-now.ppm stdout 2>/dev/null | tr -s '\n' ' ' | head -c 200; echo