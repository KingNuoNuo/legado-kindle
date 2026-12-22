systemctl restart eink-pw186.service
sleep 3
systemctl is-active eink-pw186.service
systemctl show eink-pw186.service -p MainPID --value
