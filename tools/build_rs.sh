#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-kindle-rs
cargo build --release --target armv7-unknown-linux-gnueabihf 2>&1 | tail -60
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null
