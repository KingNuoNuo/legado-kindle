export PATH=$HOME/.cargo/bin:$PATH
rustc --version; cargo --version
cd /home/jinyu/legado-kindle-rs
ls -la target target/armv7-unknown-linux-gnueabihf 2>/dev/null | head -20
ls -la target/armv7-unknown-linux-gnueabihf/release 2>/dev/null | head -20
du -sh target 2>/dev/null
echo ---legado-core
du -sh /home/jinyu/legado-core/target 2>/dev/null
ls /home/jinyu/legado-core/target/armv7-unknown-linux-gnueabihf/release 2>/dev/null | head
du -sh /home/jinyu/.cargo/registry 2>/dev/null
ls src
