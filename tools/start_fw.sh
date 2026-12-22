export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
if [ ! -e /home/jinyu/firmware-download.log ]; then
  nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink download --model kindle-paperwhite-6 5.20.1; echo DOWNLOAD_RC=$?; date' > /home/jinyu/firmware-download.log 2>&1 < /dev/null &
  echo "started pid=$!"
else
  echo "log exists"
fi
sleep 8
echo "== download log =="
tail -15 /home/jinyu/firmware-download.log 2>&1
echo "== downloads dir =="
ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -5
echo "== qemu configure =="
du -sh qemu/subprojects/slirp 2>/dev/null
ps -eo pid,etime,pcpu,cmd | grep -E 'git clone|meson setup|ninja|cc1' | grep -v grep | head -6
tail -5 /home/jinyu/eink-build.log