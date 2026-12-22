cd /home/jinyu/fbink-src
echo "== FBInk MTK/Kindle/ioctl refs =="
grep -rn -i -E 'hwtcon|mtk|mt8|eink|FBIOPAN|FBIOGET|FBIO|MXCFB|KINDLE' fbink.c fbink_internal.h fbink.h Makefile 2>/dev/null | head -80
echo "== device ids / quirks =="
grep -n -i -E 'kindle|mtk|hwtcon|pw6|paperwhite' fbink_device_id.c | head -40