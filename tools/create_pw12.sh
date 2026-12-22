export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
date
./eink create pw12 --model kindle-paperwhite-6 --profile production --firmware 5.17.1.0.4 2>&1
rc=$?
echo "CREATE_RC=$rc"
date
if [ $rc -ne 0 ]; then echo "== build dirs =="; ls -la build/ build/images 2>/dev/null | tail -20; fi
./eink list 2>&1 | head -10