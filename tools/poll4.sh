sleep 30
echo "== firmware download =="
tail -6 /home/jinyu/firmware-download.log
echo "== qemu build =="
tail -6 /home/jinyu/eink-build.log
ps -eo pid,etime,pcpu,pmem,comm | grep -E 'ninja|ld|collect2|lto' | head -6
ls -lh /home/jinyu/eink-emulator/qemu/build/qemu-system-* /home/jinyu/eink-emulator/qemu/build/kindletool 2>/dev/null | head -4
free -m | head -2