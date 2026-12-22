sleep 40
echo "== firmware =="
ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -3
tail -4 /home/jinyu/firmware-download.log
echo "== qemu build =="
tail -8 /home/jinyu/eink-build.log
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'meson setup|ninja|cc1|ld |eink download' | grep -v grep | head -5
free -m | head -2