URL="https://s3.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin"
echo "== current dl =="
ls -lh /home/jinyu/eink-emulator/build/downloads/ | tail -2
echo "== HEAD =="
curl -sI --max-time 15 "$URL" | head -8
echo "== speed IPv4 8s =="
curl -4 -s -r 0-20000000 -o /dev/null --max-time 8 -w "code=%{http_code} bytes=%{size_download} speed=%{speed_download}\n" "$URL" || true
echo "== speed default 8s =="
curl -s -r 0-20000000 -o /dev/null --max-time 8 -w "code=%{http_code} bytes=%{size_download} speed=%{speed_download}\n" "$URL" || true
echo "== qemu build =="
tail -4 /home/jinyu/eink-build.log