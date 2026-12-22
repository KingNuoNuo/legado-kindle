install -m 755 /home/jinyu/.local/src/KindleTool/KindleTool/Release/kindletool /usr/local/bin/kindletool
/usr/local/bin/kindletool -v 2>&1 | head -3
echo "== qemu status =="
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'meson|ninja|git|configure|curl' | grep -v grep | head -10
ls -la /home/jinyu/eink-emulator/qemu/subprojects/ 2>/dev/null | head -20
du -sh /home/jinyu/eink-emulator/qemu/subprojects/* 2>/dev/null
tail -5 /home/jinyu/eink-build.log