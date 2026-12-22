echo "== guest fb0 =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'for f in name bits_per_pixel stride virtual_size xres yres; do echo "$f=$(cat /sys/class/graphics/fb0/$f 2>&1)"; done; echo FB_DEV_INFO:; ls -la /sys/class/graphics/fb0/; cat /sys/class/graphics/fb0/videomode 2>/dev/null' 2>&1 | tail -25
echo "== rusttest status =="
tail -5 /home/jinyu/rusttest.log
ls -lh /home/jinyu/rusttest/target/armv7-unknown-linux-gnueabihf/release/rusttest 2>&1
ps -eo pid,etime,pcpu,comm | grep -E 'cargo|rustc|cc' | head -5