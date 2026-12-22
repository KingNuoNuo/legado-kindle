export PATH=$HOME/.cargo/bin:$PATH
ls -la /home/jinyu/legado-core/target/armv7-unknown-linux-gnueabihf/release | head -20
ls /home/jinyu/legado-core/target/armv7-unknown-linux-gnueabihf/release/deps 2>/dev/null | wc -l
ls /home/jinyu/legado-core/target/armv7-unknown-linux-gnueabihf/release/examples 2>/dev/null | head
ls /home/jinyu/legado-core/examples 2>/dev/null
grep -n "profile" -A6 /home/jinyu/legado-core/Cargo.toml || true