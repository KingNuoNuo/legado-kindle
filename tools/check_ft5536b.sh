cd /home/jinyu/eink-emulator/qemu
sed -n '180,250p' hw/i2c/ft5536g.c
echo "== where handler registered / input active =="
grep -rn -E 'ft5536g_input_handler|qemu_input_handler_register' hw/i2c/ft5536g.c
echo "== QMP input-send-event code =="
grep -rn -A30 'qmp_input_send_event' qapi/ui.json 2>/dev/null | head -40
grep -rn -A25 'void qmp_input_send_event' ui/input.c | head -40