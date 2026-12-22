cd /home/jinyu/fbink-src
echo "== ioctl defines =="
grep -rn -E 'define (MXCFB_SEND_UPDATE_MTK|MXCFB_WAIT_FOR_UPDATE_COMPLETE|MXCFB_SEND_UPDATE|MXCFB_WAIT_FOR_UPDATE_COMPLETE_PEARL)' eink | head
echo "== mxcfb structs top =="
sed -n '1,150p' eink/mxcfb-kindle.h
echo "== alt buffer =="
grep -n -B2 -A20 'struct mxcfb_alt_buffer_data' eink/mxcfb-kindle.h | head -40
echo "== fb mmap usage =="
grep -n -E 'mmap\(|memmap_fb|g_fb|frame_buffer|memcpy.*fb|write\(fbfd' fbink.c | head -30