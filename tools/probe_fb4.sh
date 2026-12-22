echo "== fb bits/name =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo "name=$(cat /sys/class/graphics/fb0/name)"; echo "bits=$(cat /sys/class/graphics/fb0/bits_per_pixel)"; echo "stride=$(cat /sys/class/graphics/fb0/stride)"; echo "rotate=$(cat /sys/class/graphics/fb0/rotate)"' 2>&1 | tail -6
echo "== cargo procs =="
ps -eo pid,ppid,etime,pcpu,pmem,cmd | grep -E 'cargo|rustc|cc1|ring' | grep -v grep | cut -c1-150 | head -12
echo "== build logs =="
tail -8 /tmp/rusttest-build.log 2>/dev/null
echo "---"; tail -5 /home/jinyu/rusttest.log 2>/dev/null