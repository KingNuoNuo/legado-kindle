ls -lh /home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/legado-worker 2>/dev/null || echo NO_BIN
pgrep -af "cargo build|legado_worker" | head -2
ls -la /home/jinyu/legado-worker/target/armv7-unknown-linux-gnueabihf/release/deps 2>/dev/null | head -5