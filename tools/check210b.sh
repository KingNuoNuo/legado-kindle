set -e
cd /home/jinyu/legado-kindle-rs
md5sum Cargo.toml src/*.rs | sort -k2
echo ---
ls -la legado-core 2>/dev/null | head -3 || true
ls -la ../legado-core/src/client.rs
md5sum ../legado-core/Cargo.toml ../legado-core/src/client.rs
echo ---
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null
ps -ef | grep -E "qemu-system|eink-qmp|legado-kindle" | grep -v grep | cut -c1-150 | head -8
