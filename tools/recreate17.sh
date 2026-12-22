export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
echo "== stop pw186 =="
python3 scripts/eink-qmp.py --machine pw186 quit 2>&1 | tail -1
sleep 3
rm -f machines/pw186/pw186.serial.sock
echo "== delete old pw12 and recreate with repaired 5.17.1 =="
./eink delete pw12 2>&1 | tail -4
./eink create pw12 --model kindle-paperwhite-6 --profile production --firmware 5.17.1.0.4 2>&1 | tail -5
echo "CREATE_RC=$?"
echo "== launch pw12 =="
nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink run pw12 --vnc 0.0.0.0:0 --serial-socket --qmp-socket; echo RUN_RC=$?; date' > /home/jinyu/pw12-run.log 2>&1 < /dev/null &
sleep 6
tail -5 /home/jinyu/pw12-run.log
ss -ltn | grep -E ':5900|:2222|:2223' || true
python3 scripts/eink-qmp.py --machine pw12 status 2>&1 | head -5