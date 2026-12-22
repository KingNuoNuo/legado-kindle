sleep 40
echo "== firmware download =="
tail -4 /home/jinyu/firmware-download.log
echo "== qemu build =="
tail -5 /home/jinyu/eink-build.log
ps -eo pid,etime,pcpu,pmem,comm | grep -E 'ninja|^ *[0-9]+ .* ld|collect2|lto' | head -5
ls -lh /home/jinyu/eink-emulator/qemu/build/qemu-system-* 2>/dev/null
free -m | head -2