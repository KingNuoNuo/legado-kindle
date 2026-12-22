sleep 45
echo "== fw186 =="
tail -6 /home/jinyu/fw186.log
ls -lh /home/jinyu/eink-emulator/build/downloads/ 2>/dev/null | tail -3
ls -d /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.18.6 2>/dev/null && echo IMPORTED || true