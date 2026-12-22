#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-kindle-rs
arm-linux-gnueabihf-objdump -T target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null | grep -o "GLIBC_[0-9.]*" | sort -Vu | tail -3
