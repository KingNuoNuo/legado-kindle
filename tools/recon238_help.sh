cd /home/jinyu/eink-emulator
echo "=== CREATE HELP ==="; ./eink create --help 2>&1 | head -40
echo "=== RUN HELP ==="; ./eink run --help 2>&1 | head -40
echo "=== DOWNLOAD HELP ==="; ./eink download --help 2>&1 | head -30
echo "=== QEMU.PY DIFF ==="; git diff -- eink_emulator/qemu.py | head -80
echo "=== NETWORKING DOC ==="; sed -n '1,80p' docs/networking.md
