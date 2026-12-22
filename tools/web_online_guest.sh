#!/bin/sh
cd /mnt/us/y026 || exit 1
pkill -9 legado-kindle 2>/dev/null
printf 'wait 50000\n' > web_wait.txt
LEGADO_WEB_PORT=1122 ./legado-kindle --data /mnt/us/y026/data --script web_wait.txt > web2.log 2>&1 &
sleep 4
echo '== exploreList'; curl -s http://127.0.0.1:1122/exploreList | head -c 420; echo
echo '== exploreBooks'; curl -sG --data-urlencode 'source=http://192.168.15.201:18080' --data-urlencode 'url=/list?page={{page}}' --data-urlencode 'page=1' http://127.0.0.1:1122/exploreBooks | head -c 420; echo
echo '== search'; curl -sG --data-urlencode 'key=测试' http://127.0.0.1:1122/bookshelf/search | head -c 520; echo
echo '== source test'; curl -s -F 'url=http://192.168.15.201:18080' -F 'key=测试' http://127.0.0.1:1122/booksource/test | head -c 360; echo
echo '== addByUrl'; curl -sG --data-urlencode 'url=http://192.168.15.201:18080/book/1' http://127.0.0.1:1122/bookshelf/addByUrl; echo
echo '== chapterList'; curl -sG --data-urlencode 'url=http://192.168.15.201:18080/book/1' http://127.0.0.1:1122/getChapterList | head -c 420; echo
echo '== content'; curl -sG --data-urlencode 'url=http://192.168.15.201:18080/book/1' --data-urlencode 'index=0' http://127.0.0.1:1122/getBookContent | head -c 360; echo
echo '== progress'; curl -s -H 'Content-Type: application/json' -d '{"url":"http://192.168.15.201:18080/book/1","index":1,"pos":5,"title":"第二章"}' http://127.0.0.1:1122/bookshelf/progress; echo
echo '== log'; tail -15 web2.log
