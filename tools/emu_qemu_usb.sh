cd /home/jinyu/eink-emulator
echo "=== qemu src dirs ==="
ls qemu/hw/misc 2>/dev/null | grep -i -E "mt|usb|eink|bell" | head -20
ls qemu/hw/usb 2>/dev/null | grep -i -E "mt|dummy|gadget" | head -10
echo "=== grep netdev property ==="
grep -rn "netdev" qemu/hw/misc/*mt* qemu/hw/usb/*mt* qemu/hw/arm/*mt* 2>/dev/null | head -15
echo "=== serial progress ==="
grep -a -c "" machines/pw186/pw186.serial.log
tail -3 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-150
