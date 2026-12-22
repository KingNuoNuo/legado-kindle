#!/bin/bash
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >/tmp/aptu.log 2>&1
apt-get install -y --no-install-recommends gcc-arm-linux-gnueabihf libc6-dev-armhf-cross >/tmp/apt-cross.log 2>&1
r=$?; echo "cross_gcc_rc=$r"; tail -3 /tmp/apt-cross.log; arm-linux-gnueabihf-gcc --version | head -1