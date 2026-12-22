cd /home/jinyu/.local/src/KindleTool
ls -la
echo "== COMPILING =="
find . -maxdepth 2 -iname '*compil*' -o -iname '*.md' | head
sed -n '1,120p' KindleTool/Makefile
echo "== qemu log tail =="
tail -8 /home/jinyu/eink-build.log