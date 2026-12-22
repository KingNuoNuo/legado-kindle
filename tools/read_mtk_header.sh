cd /home/jinyu/fbink-src
echo "== mtk-kindle.h 1-276 =="
sed -n '1,276p' eink/mtk-kindle.h
echo "== fbink_mtk init/mmap details =="
grep -n -E 'MXCFB_SEND_UPDATE_MTK|MXCFB_WAIT_FOR_UPDATE_COMPLETE|mmap|FBIOGET_FSCREENINFO|FBIOGET_VSCREENINFO|GRAYSCALE_8BIT' fbink.c | head -40