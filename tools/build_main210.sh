export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-kindle-rs
cargo build --release --target armv7-unknown-linux-gnueabihf 2>&1 | tail -80
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null