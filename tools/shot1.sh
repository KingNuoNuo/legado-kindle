cd /home/jinyu/eink-emulator
echo "== milestones =="
grep -a -E 'framework:starting|opkg|eink-addons|INFO:.*opkg|home|Home' machines/pw12/pw12.serial.log | tail -10
echo "== serial tail =="
tail -8 machines/pw12/pw12.serial.log
echo "== screenshot ppm =="
python3 scripts/eink-qmp.py --machine pw12 screendump /home/jinyu/pw12-shot.ppm 2>&1 | tail -2
ls -lh /home/jinyu/pw12-shot.ppm 2>&1
echo "== qmp status =="
python3 scripts/eink-qmp.py --machine pw12 status 2>&1 | head -6