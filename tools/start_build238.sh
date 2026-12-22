export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
echo "== install newer meson =="
python3 -m pip install --user --break-system-packages --quiet "meson>=1.5.0" 2>&1 | tail -3
/home/jinyu/.local/bin/meson --version
echo "== start qemu build =="
nohup bash -c 'export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink build; echo BUILD_RC=$?; date' > /home/jinyu/eink-build.log 2>&1 < /dev/null &
echo "build_pid=$!"
sleep 12
echo "== build log =="
tail -15 /home/jinyu/eink-build.log
echo "== procs/mem =="
ps -eo pid,etime,pcpu,pmem,comm | grep -E 'meson|ninja|cc1|configure' | head -6
free -m | head -2