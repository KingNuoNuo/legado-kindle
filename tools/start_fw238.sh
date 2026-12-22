export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
rm -f /home/jinyu/fw5186.log
nohup bash -c 'export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink download --model kindle-paperwhite-6 5.18.6; echo DL_RC=$?; date' > /home/jinyu/fw5186.log 2>&1 < /dev/null &
echo "fw_pid=$!"
sleep 8
tail -4 /home/jinyu/fw5186.log
ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -2
echo "== qemu build =="
tail -3 /home/jinyu/eink-build.log
df -h / | tail -1