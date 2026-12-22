#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-core
mkdir -p examples
cp -f /tmp/probe.rs examples/probe.rs
cargo run --release --example probe 2>&1 | tail -40
