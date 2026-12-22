cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
timeout 12 ssh $KEY -p 2222 root@127.0.0.1 'echo GUEST_ALIVE; uptime; ls /mnt/us | head -8; free -m | head -2' 2>&1 | head -12
hostname -I 2>/dev/null || ip -4 addr show | grep inet | head -3
ls -lh /home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker 2>/dev/null || echo NO_BIN_YET
pgrep -af "legado_worker" | wc -l