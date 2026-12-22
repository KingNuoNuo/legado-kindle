cd /home/jinyu/eink-emulator
echo "=== serial lab126_gui/pillow/stop lines ==="
grep -a -n -E "lab126_gui|pillow|x_setup|framework_setup|stop/waiting|killed by|terminated with" machines/pw186/pw186.serial.log | tail -30 | tr -d "\r" | cut -c1-160
