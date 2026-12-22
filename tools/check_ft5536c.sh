cd /home/jinyu/eink-emulator/qemu
sed -n '70,178p' hw/i2c/ft5536g.c
echo "== irq / bootloader refs =="
grep -n -E 'irq|bootloader|touch_report_active|FT5536G_INT|update_irq|qemu_set_irq' hw/i2c/ft5536g.c | head -50