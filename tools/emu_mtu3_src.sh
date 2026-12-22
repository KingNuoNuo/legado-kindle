cd /home/jinyu/eink-emulator
echo "=== mtu3.c head ==="
sed -n '1,80p' qemu/hw/usb/mtu3.c
echo "=== grep props/state ==="
grep -n -E "DEFINE_PROPERTY|OBJECT_DECLARE|qdev_prop|vbus|connected|attached|unplug|detach|hotplug" qemu/hw/usb/mtu3.c | head -40
