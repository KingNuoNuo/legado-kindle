cd /tmp/legado-bin
arm-linux-gnueabihf-readelf -sW --dyn-syms liblab126IGL.so.1.0 | grep -E "FUNC.*GLOBAL" | grep -E " init$|_init$|ligl_get|get_display|refresh_rect|flash_rect|damage_notify|autorefresh|ligl_display_init|open" | head -60
