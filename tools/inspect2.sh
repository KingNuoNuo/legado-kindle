cd /home/jinyu/.local/src/KindleTool
echo "== README build =="
sed -n '170,230p' README.md
echo "== Makefile head =="
sed -n '1,120p' Makefile
echo "== qemu build log tail =="
tail -15 /home/jinyu/eink-build.log
echo "== qemu processes =="
pgrep -af 'configure|meson|ninja|gcc|cc1|eink' | head -10