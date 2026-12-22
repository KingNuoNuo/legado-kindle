cd /tmp/legado-bin
echo "=== NEEDED ==="
arm-linux-gnueabihf-readelf -dW liblab126IGL.so.1.0 | grep -E "NEEDED|SONAME|RPATH|RUNPATH"
echo "=== exported ligl_display functions ==="
arm-linux-gnueabihf-readelf -sW --dyn-syms liblab126IGL.so.1.0 | grep "FUNC.*GLOBAL" | grep -E "ligl_display|ligl_init|ligl_get|luaopen|prv_display_eink_v2_init|set_epdc|frame" | head -80
echo "=== imported key libs ==="
arm-linux-gnueabihf-readelf -sW --dyn-syms liblab126IGL.so.1.0 | grep "UND" | grep -E "XOpen|XDamage|lipc|fb|ioctl|devcap|pixman|lua|gdk|gtk|evdev|EGL|GL" | head -60
