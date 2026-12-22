export PATH=$HOME/.cargo/bin:$PATH
mkdir -p ~/.cargo
if ! grep -q 'armv7-unknown-linux-gnueabihf' ~/.cargo/config.toml 2>/dev/null; then
cat > ~/.cargo/config.toml <<'EOF'
[target.armv7-unknown-linux-gnueabihf]
linker = "arm-linux-gnueabihf-gcc"
EOF
fi
rm -rf /home/jinyu/rusttest && mkdir -p /home/jinyu/rusttest/src
cat > /home/jinyu/rusttest/Cargo.toml <<'EOF'
[package]
name = "rusttest"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
regex = "1"
quick-xml = "0.36"
zip = { version = "0.6", default-features = false, features = ["deflate"] }
encoding_rs = "0.8"
percent-encoding = "2"
tiny_http = "0.12"
ureq = { version = "2", default-features = false, features = ["tls", "gzip"] }
EOF
echo 'fn main(){ println!("ok"); }' > /home/jinyu/rusttest/src/main.rs
cd /home/jinyu/rusttest
time cargo build --release --target armv7-unknown-linux-gnueabihf > /tmp/rusttest-build.log 2>&1
rc=$?
echo "build_rc=$rc"; tail -15 /tmp/rusttest-build.log
ls -lh target/armv7-unknown-linux-gnueabihf/release/rusttest 2>/dev/null
file target/armv7-unknown-linux-gnueabihf/release/rusttest 2>/dev/null