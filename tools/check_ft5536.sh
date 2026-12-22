cd /home/jinyu/eink-emulator/qemu
grep -n -i -E 'qemu_input|input_handler|register|mouse' hw/i2c/ft5536g.c | head -40
echo "== how touch is delivered =="
grep -n -B3 -A25 'qemu_input_handler_register\|qemu_add_mouse_event_handler\|ft5536g_input' hw/i2c/ft5536g.c | head -80
echo "== qmp tap python lines 494-545 =="
sed -n '494,548p' /home/jinyu/eink-emulator/scripts/eink-qmp.py