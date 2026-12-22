export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
kindletool -v 2>&1 | head -2
echo "== eink models (kindle) =="
./eink models 2>&1 | grep -i -E 'paperwhite-6|basic-2022|basic-2024|colorsoft' | head -8
echo "== versions pw6 =="
timeout 45 ./eink versions --model kindle-paperwhite-6 2>&1 | head -15
echo "== qemu build log =="
tail -15 /home/jinyu/eink-build.log
ps -eo pid,etime,pcpu,pmem,cmd | grep -E 'meson|ninja|gcc|cc1|ld |git clone' | grep -v grep | head -8