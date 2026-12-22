export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
echo "== stop pw12 =="
python3 scripts/eink-qmp.py --machine pw12 quit 2>&1 | tail -2
sleep 3
ps -eo pid,cmd | grep qemu-system-aarch64 | grep -v grep | cut -c1-80 || true
rm -f machines/pw12/pw12.serial.sock
echo "== create pw186 =="
./eink create pw186 --model kindle-paperwhite-6 --profile production --firmware 5.18.6 2>&1 | tail -8
echo "CREATE_RC=$?"
echo "== launch pw186 =="
nohup bash -c 'export PATH=/usr/local/bin:$PATH; cd /home/jinyu/eink-emulator; date; ./eink run pw186 --vnc 0.0.0.0:0 --serial-socket --qmp-socket; echo RUN_RC=$?; date' > /home/jinyu/pw186-run.log 2>&1 < /dev/null &
sleep 6
tail -6 /home/jinyu/pw186-run.log
ss -ltn | grep -E ':5900|:2222|:2223' || true
python3 scripts/eink-qmp.py --machine pw186 status 2>&1 | head -5