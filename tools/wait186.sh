for i in $(seq 1 60); do
  if [ -d /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.18.6 ] || grep -q -E 'DL186_RC=' /home/jinyu/fw186.log; then break; fi
  sleep 3
done
echo "== fw186 log tail =="
tail -6 /home/jinyu/fw186.log
ls -lh /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.18.6/ 2>/dev/null | head -10
echo "== 5.17.1 dir =="
ls -lh /home/jinyu/eink-emulator/firmware/versions/kindle-paperwhite-6/5.17.1.0.4/