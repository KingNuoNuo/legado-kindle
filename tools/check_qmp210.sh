cd /home/jinyu/eink-emulator
ls scripts | grep -i qmp
python3 scripts/eink-qmp.py --help 2>&1 | head -20
ls machines 2>/dev/null | head