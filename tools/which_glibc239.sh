#!/bin/bash
cd /home/jinyu/legado-kindle-rs
arm-linux-gnueabihf-objdump -T target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null | grep "GLIBC_2.39"
