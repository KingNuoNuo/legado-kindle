URL="https://s3.us-east-1.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin"
echo "== single repeated 6s =="
for i in 1 2 3; do
  curl -4 -s -r 0-20000000 -o /dev/null --max-time 6 -w "try$i code=%{http_code} bytes=%{size_download} speed=%{speed_download}\n" "$URL" || true
done
echo "== 4 parallel 6s =="
rm -f /tmp/sp_*; for i in 1 2 3 4; do
  s=$(( (i-1)*20000000 )); e=$(( i*20000000-1 ))
  curl -4 -s -r $s-$e -o /tmp/sp_$i --max-time 6 "$URL" &
done
wait
ls -l /tmp/sp_* | awk '{s+=$5} END {print "total_bytes="s" avg_speed="s/6}'
rm -f /tmp/sp_*
echo "== dns =="
getent ahostsv4 s3.us-east-1.amazonaws.com | awk '{print $1}' | sort -u
echo "== qemu =="
tail -6 /home/jinyu/eink-build.log