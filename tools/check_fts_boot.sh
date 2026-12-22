cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 8 ssh $KEY -p 2222 root@127.0.0.1 'dmesg | grep -i fts | sed -n "20,80p"' 2>&1 | tail -45
echo "== qemu ft5536g write/bootloader logic =="
sed -n '290,335p' qemu/hw/i2c/ft5536g.c
sed -n '375,425p' qemu/hw/i2c/ft5536g.c