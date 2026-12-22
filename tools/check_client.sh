#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-core
grep -q "pub mod client" src/lib.rs || echo "pub mod client;" >> src/lib.rs
cargo check --target armv7-unknown-linux-gnueabihf 2>&1 | grep -E "^(error|warning: unused)" -A8 | head -140
