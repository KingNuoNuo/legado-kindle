cd /tmp/legado-bin
arm-linux-gnueabihf-objdump -d -M force-thumb --start-address=0xd340 --stop-address=0xd3c0 liblab126IGL.so.1.0 | tail -n +7 | head -40
