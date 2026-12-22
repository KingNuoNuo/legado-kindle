#!/bin/sh
cd /mnt/us/y026 || exit 1
pkill -9 legado-kindle 2>/dev/null
printf 'wait 35000\n' > web_wait.txt
LEGADO_WEB_PORT=1122 ./legado-kindle --data /mnt/us/y026/data --script web_wait.txt > web.log 2>&1 &
sleep 4
echo '== index'; curl -s -o /tmp/web_index.html -w '%{http_code} %{size_download}\n' http://127.0.0.1:1122/; grep -o 'EINK READER' /tmp/web_index.html | head -1
echo '== shelf'; curl -s http://127.0.0.1:1122/bookshelf/list | head -c 420; echo
echo '== cover'; curl -s -o /tmp/cover.png -w '%{http_code} %{content_type} %{size_download}\n' 'http://127.0.0.1:1122/cover?path=local:fe4cf0d2f6214ff7'
echo '== chapters'; curl -s 'http://127.0.0.1:1122/getChapterList?url=local:fe4cf0d2f6214ff7' | head -c 280; echo
echo '== content'; curl -s 'http://127.0.0.1:1122/getBookContent?url=local:fe4cf0d2f6214ff7&index=0' | head -c 220; echo
echo '== filelist'; curl -s 'http://127.0.0.1:1122/file/list?path=/mnt/us/y026/data/inbox' | head -c 380; echo
echo '== save rule'; printf '%s' '{"name":"web测试","pattern":"测试","replacement":"TEST","isRegex":false,"isEnabled":true,"order":1,"group":""}' > /tmp/rule.json; curl -s -H 'Content-Type: text/plain' --data-binary @/tmp/rule.json http://127.0.0.1:1122/saveReplaceRule; echo
echo '== get rules'; curl -s http://127.0.0.1:1122/getReplaceRules | head -c 280; echo
echo '== upload'; printf '第1章 网页上传\n网页上传测试内容。\n' > /tmp/web_book.txt; curl -s -F 'path=/mnt/us/y026/data/inbox' -F 'fileName=web_book.txt' -F 'toShelf=true' -F 'file=@/tmp/web_book.txt' http://127.0.0.1:1122/file/upload; echo
echo '== shelf after upload'; curl -s http://127.0.0.1:1122/bookshelf/list | grep -o 'web_book[^"}]*' | head -3
echo '== tts page'; curl -s -o /dev/null -w '%{http_code} %{size_download}\n' http://127.0.0.1:1122/importTts/index.html
echo '== mcp absent'; curl -s -o /dev/null -w '%{http_code}\n' -X POST http://127.0.0.1:1122/mcp -d '{}'
echo '== web log'; tail -12 web.log
