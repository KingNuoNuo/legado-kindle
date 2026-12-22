set -e
cat /home/jinyu/.cargo/config.toml 2>/dev/null || cat /home/jinyu/.cargo/config 2>/dev/null || true
echo ---
ls /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/deps 2>/dev/null | wc -l
ls /home/jinyu/legado-core/target 2>/dev/null || true
ls /home/jinyu/legado-kindle-rs/examples 2>/dev/null || true
cd /home/jinyu/legado-kindle-rs && $HOME/.cargo/bin/cargo --version && rustc --version
echo ---
ls /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
