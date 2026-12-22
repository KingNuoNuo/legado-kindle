#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-core
cargo check --target armv7-unknown-linux-gnueabihf 2>&1 | tail -60
