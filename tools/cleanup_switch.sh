export PATH=/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
echo "== stop any qmp instances =="
python3 scripts/eink-qmp.py --machine pw12 quit 2>&1 | tail -1 || true
python3 scripts/eink-qmp.py --machine pw186 quit 2>&1 | tail -1 || true
sleep 3
echo "== remaining qemu =="
ps -eo pid,user,comm | grep qemu-system || echo none
rm -f machines/pw12/pw12.serial.sock machines/pw186/pw186.serial.sock
echo "== delete pw12 =="
./eink delete pw12 2>&1 | tail -3
echo "== list =="
./eink list 2>&1 | head -8