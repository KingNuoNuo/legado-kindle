export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink build; echo BUILD_RC=$?; date' > /home/jinyu/eink-build.log 2>&1 < /dev/null &
echo "build_pid=$!"
nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink download --model kindle-paperwhite-6 5.17.1.0.4; echo DOWNLOAD_RC=$?; date' > /home/jinyu/firmware-download.log 2>&1 < /dev/null &
echo "download_pid=$!"
sleep 15
echo "== build log =="
tail -12 /home/jinyu/eink-build.log
echo "== download log =="
tail -6 /home/jinyu/firmware-download.log
ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -3
echo "== procs =="
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'meson setup|ninja|cc1|eink download' | grep -v grep | head -6