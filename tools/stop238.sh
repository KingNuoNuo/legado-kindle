systemctl stop eink-pw186.service
sleep 1
systemctl is-active eink-pw186.service || true
ps -ef | grep "[q]emu-system-aarch64" | head -3 || true
