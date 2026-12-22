echo "== guest fb =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'echo name=$(cat /sys/class/graphics/fb0/name); echo bits=$(cat /sys/class/graphics/fb0/bits_per_pixel); echo stride=$(cat /sys/class/graphics/fb0/stride); echo vsize=$(cat /sys/class/graphics/fb0/virtual_size); echo mode=$(cat /sys/class/graphics/fb0/mode); echo FONTS_CJK:; ls /usr/java/lib/fonts | grep -i -E "hei|song|noto|cjk|kai|ming|droid|fallback|han|wqy|source" | head -20; echo FONTS_ALL_COUNT:; ls /usr/java/lib/fonts | wc -l; echo OTHER_FONTS:; find /usr/share/fonts /mnt/us/fonts -type f 2>/dev/null | head -15' 2>&1 | tail -30
echo "== continue rusttest build =="
export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/rusttest
nohup bash -c 'export PATH=$HOME/.cargo/bin:$PATH; cd /home/jinyu/rusttest; cargo build --release --target armv7-unknown-linux-gnueabihf; echo BUILD_RC=$?' > /home/jinyu/rusttest.log 2>&1 < /dev/null &
echo "started rusttest build pid=$!"