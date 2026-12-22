export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-kindle-rs
cargo build --release --target armv7-unknown-linux-gnueabihf > /tmp/legado-build.log 2>&1
rc=$?
echo "build_rc=$rc"
grep -E '^(error|warning: unused)' -A5 /tmp/legado-build.log | head -40
tail -8 /tmp/legado-build.log
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null
file target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null