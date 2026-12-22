cd /tmp/legado-bin
arm-linux-gnueabihf-objdump -d -M force-thumb --start-address=0xd8d4 --stop-address=0xdc38 liblab126IGL.so.1.0 | tail -n +7 > /tmp/igl_prep.asm
wc -l /tmp/igl_prep.asm
cat /tmp/igl_prep.asm
