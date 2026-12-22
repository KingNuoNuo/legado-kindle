export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
echo "== pw6 versions 5.1x =="
timeout 50 ./eink versions --model kindle-paperwhite-6 2>&1 | grep -E '^5\.1[5-8]' | tail -25
echo "== basic2024 5.17 =="
timeout 50 ./eink versions --model kindle-basic-2024 2>&1 | grep -E '^5\.17' | head
echo "== download size now =="
ls -lh build/downloads/ | tail -3