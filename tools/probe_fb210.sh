export PATH=$HOME/.cargo/bin:$PATH
echo "== rusttest build =="
ls -lh /home/jinyu/rusttest/target/armv7-unknown-linux-gnueabihf/release/rusttest 2>&1
tail -6 /tmp/rusttest-build.log 2>/dev/null
echo "== guest fb0 sysfs =="
timeout 8 ssh -o BatchMode=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=3 -i /home/jinyu/eink-emulator/build/ssh/id_ed25519 -p 2222 root@127.0.0.1 'for f in name bits_per_pixel stride virtual_size mode; do printf "%s=" "$f"; cat /sys/class/graphics/fb0/$f 2>&1; echo; done; echo FONTS:; ls -lh /usr/java/lib/fonts 2>/dev/null | head -20; echo USR_JAVA_FONTS:; find /usr -maxdepth 4 -name "*.ttf" -o -name "*.ttc" 2>/dev/null | head -15; echo MOUNT:; mount | grep " /mnt/us "; echo FREE:; free -m | head -2' 2>&1 | tail -40
echo "== repo guest additions =="
find /home/jinyu/eink-emulator/guest-additions -maxdepth 4 -iname '*fbink*' -o -iname '*jbsh*' 2>/dev/null | head -15
ls /home/jinyu/eink-emulator/guest-additions/kindle/downloads 2>/dev/null | head