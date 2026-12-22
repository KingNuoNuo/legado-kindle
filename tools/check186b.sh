cd /home/jinyu/eink-emulator
echo "== serial last 12 =="
tail -12 machines/pw186/pw186.serial.log | tr -d '\r'
echo "== guest procs cvm/java =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; ls -d /proc/[0-9]* | wc -l; grep -l cvm /proc/[0-9]*/cmdline 2>/dev/null | head -3; grep -a -E "framework:starting|framework stopped|JVM" /var/log/messages | tail -6' 2>&1 | tail -12