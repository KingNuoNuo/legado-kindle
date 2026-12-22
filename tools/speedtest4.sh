URL="https://s3.us-east-1.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin"
echo "== 16 parallel 6s =="
rm -f /tmp/sp_*; for i in $(seq 1 16); do
  s=$(( (i-1)*2000000 )); e=$(( i*2000000-1 ))
  curl -4 -s -r $s-$e -o /tmp/sp_$i --max-time 6 "$URL" &
done
wait
ls -l /tmp/sp_* | awk '{s+=$5} END {print "total_bytes="s" avg_speed="s/6}'
rm -f /tmp/sp_*
echo "== qemu link =="
tail -8 /home/jinyu/eink-build.log
ps -eo pid,etime,pcpu,pmem,rss,cmd | grep -E 'ninja|ld |lto|cc1' | grep -v grep | head -5
free -m | head -2