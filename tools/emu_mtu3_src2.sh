cd /home/jinyu/eink-emulator
grep -n -E "mtu3|vbus|usb" qemu/hw/arm/mt8113.c | head -40
echo "=== mtu3.c vbus/connected ==="
grep -n -E "vbus|0xc84|connected|qdev_init_gpio|DEFINE_PROPERTY|powered" qemu/hw/usb/mtu3.c | head -30
