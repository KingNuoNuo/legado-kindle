cd /home/jinyu/eink-emulator
echo "=== service ==="; systemctl is-active eink-pw186.service; systemctl show eink-pw186.service -p MainPID --value; uptime
echo "=== serial grep panic/reboot ==="
grep -a -i -E "panic|Oops|BUG:|reboot|restart|Watchdog|g_ether|mtu3|Call trace|Unable to handle" machines/pw186/pw186.serial.log | tail -25 | tr -d "\r" | cut -c1-190
echo "=== serial tail ==="; tail -6 machines/pw186/pw186.serial.log | tr -d "\r" | cut -c1-160
echo "=== size/mtime ==="; ls -la machines/pw186/pw186.serial.log
