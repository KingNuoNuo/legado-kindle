sleep 25
echo "== firmware download =="
tail -6 /home/jinyu/firmware-download.log
ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -3
echo "== qemu =="
du -sh /home/jinyu/eink-emulator/qemu/subprojects/slirp 2>/dev/null
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'git clone|meson setup|ninja|cc1|ld ' | grep -v grep | head -6
tail -6 /home/jinyu/eink-build.log
pkg-config --modversion slirp 2>&1