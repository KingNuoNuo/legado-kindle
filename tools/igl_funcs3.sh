cd /tmp/legado-bin
echo "=== set_fullflash_sensitivity ==="
arm-linux-gnueabihf-objdump -d -M force-thumb --start-address=0xf0bc --stop-address=0xf324 liblab126IGL.so.1.0 | tail -n +7 | head -160
echo "=== handle_sensitivity_triggered (part) ==="
arm-linux-gnueabihf-objdump -d -M force-thumb --start-address=0xd340 --stop-address=0xd550 liblab126IGL.so.1.0 | tail -n +7 | head -200
