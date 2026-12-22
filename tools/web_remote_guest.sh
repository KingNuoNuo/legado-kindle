#!/bin/sh
cd /mnt/us/y027 || exit 1
pkill -9 legado-kindle 2>/dev/null
printf 'wait 30000\n' > web_wait.txt
LEGADO_WEB_PORT=1122 ./legado-kindle --data /mnt/us/y027/data --script web_wait.txt > web3.log 2>&1 &
sleep 4
echo '== remote cover'; curl -s -o /tmp/remcover.jpg -w '%{http_code} %{content_type} %{size_download}\n' 'http://127.0.0.1:1122/cover?path=http%3A%2F%2F192.168.15.201%3A18082%2Fsidecar_book.jpg'
echo '== import source url'; curl -s -X POST 'http://127.0.0.1:1122/importBookSourcesFromUrl?url=http%3A%2F%2F192.168.15.201%3A18082%2Ftest_source.json' | head -c 300; echo
echo '== log'; tail -8 web3.log
