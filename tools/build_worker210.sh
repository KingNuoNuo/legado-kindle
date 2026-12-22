export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-worker
cargo build --release --target armv7-unknown-linux-gnueabihf 2>&1 | tail -50
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-worker 2>/dev/null