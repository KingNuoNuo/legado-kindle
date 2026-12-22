cd /home/jinyu/eink-emulator
echo "== serial lines around sys99 =="
grep -a -n 'sys99' machines/pw12/pw12.serial.log | tail -2
n=$(grep -a -n 'sys99' machines/pw12/pw12.serial.log | tail -1 | cut -d: -f1)
sed -n "$((n-5)),$((n+45))p" machines/pw12/pw12.serial.log | tr -d '\r'
echo "== guest =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo PROCS:; for p in /proc/[0-9]*; do printf "%s " "$p"; tr "\0" " " < "$p/cmdline" 2>/dev/null; echo; done | head -40; echo MOUNTS:; mount | head -15; echo LOGS:; ls -la /var/log | head -15; echo INIT:; ls -la /etc/init.d | head -12' 2>&1 | tail -70