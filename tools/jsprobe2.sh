#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /tmp/jsprobe
cat > Cargo.toml <<'EOF'
[package]
name = "jsprobe"
version = "0.1.0"
edition = "2021"

[dependencies]
rquickjs = { version = "0.7", features = ["bindgen"] }
EOF
cargo build --release --target armv7-unknown-linux-gnueabihf 2>&1 | tail -20
ls -lh target/armv7-unknown-linux-gnueabihf/release/jsprobe 2>/dev/null
file target/armv7-unknown-linux-gnueabihf/release/jsprobe 2>/dev/null
