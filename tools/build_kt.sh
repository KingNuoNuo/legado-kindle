cd /home/jinyu/.local/src/KindleTool
make -j2 > /home/jinyu/kindletool-build.log 2>&1
r=$?
echo "kindletool build rc=$r"
tail -25 /home/jinyu/kindletool-build.log
ls -l KindleTool/Release/kindletool 2>&1
echo "== qemu log =="
tail -12 /home/jinyu/eink-build.log
pgrep -af 'ninja|meson|gcc|cc1|ld ' | head -5