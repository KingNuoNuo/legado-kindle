cd /tmp/legado-bin
echo "=== handle_sensitivity_triggered ==="
arm-linux-gnueabihf-objdump -d --start-address=0xd341 --stop-address=0xd551 liblab126IGL.so.1.0 | tail -n +7
echo "=== handle_sensitivity_accrue ==="
arm-linux-gnueabihf-objdump -d --start-address=0xd551 --stop-address=0xd7c9 liblab126IGL.so.1.0 | tail -n +7
