cd /tmp/legado-bin
for f in prv_display_eink_v2_handle_sensitivity_triggered prv_display_eink_v2_handle_sensitivity_accrue prv_display_eink_v2_update_prepare_to_send ligl_display_eink_v2_set_fullflash_sensitivity ligl_display_set_sensitivity; do
  echo "================ $f ================"
  arm-linux-gnueabihf-objdump -d --disassemble=$f liblab126IGL.so.1.0 | sed -n '1,260p'
done
