sleep 40
echo "== firmware download =="
tail -5 /home/jinyu/firmware-download.log
echo "== qemu build =="
tail -6 /home/jinyu/eink-build.log
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'ninja|collect2|/ld ' | grep -v grep | head -4
ls -lh /home/jinyu/eink-emulator/qemu/build/qemu-system-* /home/jinyu/eink-emulator/qemu/build/qemu-img 2>/dev/null
free -m | head -2