#!/bin/sh
P=com.lab126.powerd
orig=$(lipc-get-prop $P currentAmberLevel)
echo "orig_level=$orig"
for v in 1 5 10 24 30 100; do
  lipc-set-prop $P currentAmberLevel $v 2>&1
  sleep 0.3
  cur=$(lipc-get-prop $P currentAmberLevel 2>&1)
  a1=$(lipc-get-prop $P amberOneRawIntensity 2>&1)
  a2=$(lipc-get-prop $P amberTwoRawIntensity 2>&1)
  fl=$(lipc-get-prop $P flRawIntensity 2>&1)
  bl0=$(cat /sys/class/backlight/fp9967-bl0/brightness 2>&1)
  bl1=$(cat /sys/class/backlight/fp9967-bl1/brightness 2>&1)
  echo "try=$v cur=$cur a1=$a1 a2=$a2 flRaw=$fl bl0=$bl0 bl1=$bl1"
done
lipc-set-prop $P currentAmberLevel $orig 2>&1
sleep 0.3
echo "restored=$(lipc-get-prop $P currentAmberLevel 2>&1) bl0=$(cat /sys/class/backlight/fp9967-bl0/brightness 2>&1) bl1=$(cat /sys/class/backlight/fp9967-bl1/brightness 2>&1)"
