cd /home/jinyu/eink-emulator
sed -n '106990,107105p' machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-180
