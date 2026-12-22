cd /home/jinyu/eink-emulator
wc -l machines/pw186/pw186.serial.log
grep -a -n "lab126_gui" machines/pw186/pw186.serial.log | tail -20 | tr -d "\r" | cut -c1-200
echo "=== after last lab126_gui line, init/upstart msgs ==="
grep -a -n -E "init\.exe|upstart|stop/waiting|start/running|killed by|terminated" machines/pw186/pw186.serial.log | tail -15 | tr -d "\r" | cut -c1-170
