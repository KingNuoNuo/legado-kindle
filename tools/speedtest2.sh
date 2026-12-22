URL="https://s3.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin"
echo "== http =="
curl -4 -s -r 0-20000000 -o /dev/null --max-time 8 -w "http code=%{http_code} bytes=%{size_download} speed=%{speed_download}\n" "http://s3.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin" || true
echo "== s3.us-east-1 =="
curl -4 -s -r 0-20000000 -o /dev/null --max-time 8 -w "use1 code=%{http_code} bytes=%{size_download} speed=%{speed_download}\n" "https://s3.us-east-1.amazonaws.com/firmwaredownloads/update_kindle_all_new_paperwhite_12th_5.17.1.0.4.bin" || true
echo "== build tail =="
tail -6 /home/jinyu/eink-build.log
ls -lh /home/jinyu/eink-emulator/build/downloads/ | tail -2