export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
echo "== versions pw6 =="
timeout 60 ./eink versions --model kindle-paperwhite-6 2>&1 | head -18
echo "== versions basic2022 =="
timeout 60 ./eink versions --model kindle-basic-2022 2>&1 | head -12
echo "== qemu configure status =="
ps -eo pid,etime,pcpu,cmd | grep -E 'git clone|meson|ninja|cc1' | grep -v grep | head -6
du -sh qemu/subprojects/slirp 2>/dev/null
tail -4 /home/jinyu/eink-build.log