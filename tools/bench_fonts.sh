#!/bin/sh
echo "== ST/Chinese font files =="
ls -l /usr/java/lib/fonts/ST*.ttf /usr/java/lib/fonts/*Song* /usr/java/lib/fonts/*Hei* 2>/dev/null
echo "== benchmark =="
for f in /usr/java/lib/fonts/ST*.ttf /usr/java/lib/fonts/STSong*.ttf; do
  [ -f "$f" ] || continue
  n=$(basename "$f")
  sz=$(wc -c < "$f")
  out=$(/tmp/prof-eink2 --data /mnt/us/legado-kindle --font "$f" --render-pgm /tmp/fb.pgm 2>&1 | grep 'boot: body font')
  echo "$n size=$sz $out"
done
rm -f /tmp/fb.pgm
