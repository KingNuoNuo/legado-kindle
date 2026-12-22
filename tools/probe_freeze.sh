#!/bin/sh
P=$(pidof legado-kindle-run | awk '{print $1}')
echo pid=$P
if [ -n "$P" ]; then
  grep -E 'State|VmRSS|Threads' /proc/$P/status 2>/dev/null
  U1=$(awk '{print $14+$15}' /proc/$P/stat 2>/dev/null); echo cpu1=$U1
  cat /proc/$P/wchan 2>/dev/null; echo
  ls -l /proc/$P/fd 2>/dev/null | tail -12
  sleep 2
  U2=$(awk '{print $14+$15}' /proc/$P/stat 2>/dev/null); echo cpu2=$U2
fi
echo ---LOG---
ls -l /mnt/us/legado-kindle/legado.log
tail -c 1500 /mnt/us/legado-kindle/legado.log | tail -16 | cut -c1-180
echo ---LIB---
cat /mnt/us/legado-kindle/library.json | head -30
echo ---BOOKS---
ls -la /mnt/us/books | base64
