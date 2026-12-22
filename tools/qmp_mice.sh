cd /home/jinyu/eink-emulator
python3 scripts/eink-qmp.py --machine pw186 hmp "info mice" 2>&1 | head -20
python3 scripts/eink-qmp.py --machine pw186 qmp query-mice 2>&1 | head -30