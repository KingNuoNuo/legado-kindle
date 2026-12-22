cd /home/jinyu/fbink-src
echo "== mtk struct rest =="
sed -n '276,340p' eink/mtk-kindle.h
echo "== ioctl numbers =="
grep -n -E 'MXCFB_SEND_UPDATE_MTK|MXCFB_WAIT_FOR_UPDATE_COMPLETE|FBIOGET_VSCREENINFO|FBIOGET_FSCREENINFO' eink/*.h eink/*/*.h 2>/dev/null | head -20
echo "== mxcfb structs =="
grep -n -A12 -E 'struct mxcfb_rect|struct mxcfb_update_marker_data|struct mxcfb_alt_buffer_data|#define MXCFB_SEND_UPDATE_MTK|#define MXCFB_WAIT_FOR_UPDATE_COMPLETE' eink/mxcfb-kindle.h eink/mtk-kindle.h | head -80
echo "== refresh function boundaries =="
sed -n '2563,2582p' fbink.c
sed -n '2630,2685p' fbink.c
echo "== memmap_fb =="
grep -n -A35 'static int memmap_fb' fbink.c | head -50