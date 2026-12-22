cd /tmp/legado-bin
echo "=== ligl_init ==="
arm-linux-gnueabihf-objdump -d -M force-thumb --start-address=0x8634 --stop-address=0x870c liblab126IGL.so.1.0 | tail -n +7
echo "=== ligl_display_eink_v2_init head ==="
arm-linux-gnueabihf-objdump -d -M force-thumb --start-address=0x102a0 --stop-address=0x10420 liblab126IGL.so.1.0 | tail -n +7 | head -100
