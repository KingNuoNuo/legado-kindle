cd /home/jinyu/eink-emulator/qemu
echo "== ft5536g input hooks =="
grep -n -E 'qemu_input|input_handler|qemu_add|touch|mouse|event' hw/i2c/ft5536g.c | head -40
echo "== eink-qmp tap input-send-event =="
grep -n -E 'input-send-event|input-send|tap' /home/jinyu/eink-emulator/scripts/eink-qmp.py | head -20
echo "== guest dmesg touch =="
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'dmesg | grep -i -E "fts|touch|input" | tail -15' 2>&1 | tail -18