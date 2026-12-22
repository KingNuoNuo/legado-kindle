cd /home/jinyu/eink-emulator/qemu
sed -n '100,200p' ui/input.c
echo "== handler activate / current =="
grep -n -E 'qemu_input_handler_activate|input_handler|kbd_put|qemu_input_event_send_impl|qemu_input_queue' ui/input.c | head -40