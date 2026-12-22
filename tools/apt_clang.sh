#!/bin/bash
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq 2>&1 | tail -2
apt-get install -y -qq clang libclang-dev 2>&1 | tail -5
which clang
ls /usr/lib/llvm-*/lib/libclang.so* 2>/dev/null | head -3
