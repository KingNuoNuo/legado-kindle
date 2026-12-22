#!/bin/bash
rm -f /home/jinyu/eink-emulator/machines/pw186/pw186.serial.sock
systemctl start eink-pw186.service
sleep 5
echo "== status =="
systemctl is-active eink-pw186.service
systemctl show eink-pw186.service -p MainPID -p ExecMainStartTimestamp --value
ss -ltn | grep -E ':5900|:2222|:2223' || echo "no listeners"
echo "== serial early =="
tail -3 /home/jinyu/eink-emulator/machines/pw186/pw186.serial.log 2>/dev/null | tr -d '\r'