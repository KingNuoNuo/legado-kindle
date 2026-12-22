set -e
echo "=== host repo ==="
ls -la /home/jinyu/legado-kindle-rs 2>/dev/null | head -20
ls -la /home/jinyu/legado-kindle-rs/src 2>/dev/null | head -20
ls -la /home/jinyu/legado-core 2>/dev/null | head
echo "=== diff-ish ==="
md5sum /home/jinyu/legado-kindle-rs/src/ui.rs /home/jinyu/legado-kindle-rs/src/main.rs 2>/dev/null
wc -l /home/jinyu/legado-kindle-rs/src/ui.rs /home/jinyu/legado-kindle-rs/src/main.rs 2>/dev/null
echo "=== cargo ==="
$HOME/.cargo/bin/cargo --version 2>&1 || cargo --version 2>&1
ls /usr/lib/llvm-19/lib 2>/dev/null | head -3
ls -lh /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null
