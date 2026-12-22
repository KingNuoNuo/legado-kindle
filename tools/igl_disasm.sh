cd /tmp/legado-bin
arm-linux-gnueabihf-readelf -sW liblab126IGL.so.1.0 | grep -E "handle_sensitivity_triggered|update_prepare_to_send|handle_sensitivity_accrue|set_fullflash_sensitivity|ligl_display_set_sensitivity" | head -20
arm-linux-gnueabihf-objdump -d liblab126IGL.so.1.0 > igl.asm
wc -l igl.asm
