for i in $(seq 1 85); do
  if grep -q 'BUILD_RC=' /home/jinyu/eink-build.log 2>/dev/null && grep -q 'DL_RC=' /home/jinyu/fw5186.log 2>/dev/null; then break; fi
  sleep 4
done
echo "== build log tail =="
tail -12 /home/jinyu/eink-build.log
echo "== fw log tail =="
tail -6 /home/jinyu/fw5186.log
echo "== binaries =="
ls -lh /home/jinyu/eink-emulator/qemu/build/qemu-system-* /home/jinyu/eink-emulator/qemu/build/qemu-img 2>/dev/null
echo "== firmware dir =="
ls -lh /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.18.6/ 2>/dev/null | head -8
echo "== disk/mem =="
df -h / | tail -1
free -m | head -2
echo "== procs =="
ps -eo pid,etime,pcpu,pmem,comm | grep -E 'ninja|cc1|eink|meson' | head -5