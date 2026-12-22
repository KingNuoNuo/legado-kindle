cd /home/jinyu/eink-emulator
echo "== serial grep =="
grep -a -n -E 'eink|opkg|framework|userstore|jbsh|startup|init' machines/pw12/pw12.serial.log | tail -25
echo "== guest ps =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'cat /proc/uptime; ps w | head -30; ls -la /var/local 2>&1 | head -15; ls -la /mnt/us 2>&1 | head' 2>&1 | tail -45