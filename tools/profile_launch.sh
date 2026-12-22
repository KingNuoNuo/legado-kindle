#!/bin/sh
now() { cut -d' ' -f1 /proc/uptime; }
last=$(now)
mark() {
  n=$(now)
  awk -v a="$last" -v b="$n" -v l="$1" 'BEGIN{printf "T %-22s %7.3fs\n", l, b-a}'
  last=$n
}
KEYAPP=/mnt/us/kmc/kpm/packages/legado-kindle/app
DATA=/mnt/us/legado-kindle
FONT=/usr/java/lib/fonts/STHeitiMedium.ttf
echo "== pre =="
ls -l "$KEYAPP/legado-kindle" "$KEYAPP/legado-worker" "$KEYAPP/ui-font.ttf" "$DATA/splash.png" /mnt/us/libkh/bin/fbink 2>&1
for p in $(ps -ef | grep -E "legado-kindle-run|legado-worker-run" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
for p in $(ps -ef | grep -E "packages/legado-kindle/app/run.sh" | awk '{print $2}'); do kill "$p" 2>/dev/null || true; done
usleep 500000 2>/dev/null || sleep 1
last=$(now)
cp "$KEYAPP/legado-kindle" /tmp/prof-eink-run 2>/dev/null && chmod +x /tmp/prof-eink-run
mark "copy main binary"
cp "$KEYAPP/legado-worker" /tmp/prof-worker-run 2>/dev/null && chmod +x /tmp/prof-worker-run
mark "copy worker"
cp "$KEYAPP/ui-font.ttf" /tmp/prof-ui-font.ttf 2>/dev/null
mark "copy ui font (ref)"
dd if=/dev/fb0 of=/tmp/prof-fb.dump bs=1272 count=1696 2>/dev/null
mark "dd fb0 dump"
lipc-set-prop com.lab126.pillow disableEnablePillow disable >/dev/null 2>&1 || true
mark "pillow disable"
killall -STOP awesome >/dev/null 2>&1 || true
mark "awesome STOP"
FBINK=/mnt/us/libkh/bin/fbink
SPLASH=$DATA/splash.png
if [ -x "$FBINK" ] && [ -f "$SPLASH" ]; then
  "$FBINK" -q -f -k -w -B BLACK -W GC16 >/dev/null 2>&1 || true
  mark "fbink black GC16"
  "$FBINK" -q -f -k -w -B WHITE -W GC16 >/dev/null 2>&1 || true
  mark "fbink white GC16"
  "$FBINK" -q -f -w -W GC16 -g "file=$SPLASH,w=0,h=0,halign=CENTER,valign=CENTER" >/dev/null 2>&1 || true
  mark "fbink splash GC16"
fi
usleep 300000 2>/dev/null || sleep 1
mark "usleep 300000"
printf 'wait 500\n' > /tmp/prof_wait.txt
/tmp/prof-eink-run --data "$DATA" --font "$FONT" --render-pgm /tmp/prof-shelf.pgm >/tmp/prof_render.log 2>&1
mark "app render-pgm only"
/tmp/prof-eink-run --data "$DATA" --font "$FONT" --input /dev/input/event1 --script /tmp/prof_wait.txt >/tmp/prof_app.log 2>&1
mark "app script total(+500ms)"
echo "== app logs =="
cat /tmp/prof_render.log | head -8
echo "---"
cat /tmp/prof_app.log | head -15
killall -CONT awesome >/dev/null 2>&1 || true
lipc-set-prop com.lab126.pillow disableEnablePillow enable >/dev/null 2>&1 || true
rm -f /tmp/prof-eink-run /tmp/prof-worker-run /tmp/prof-ui-font.ttf /tmp/prof-fb.dump /tmp/prof_wait.txt /tmp/prof-shelf.pgm
echo PROFILE_DONE
