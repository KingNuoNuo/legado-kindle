#!/bin/bash
set -e
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
FONT=/home/jinyu/legado-kindle-rs/kpm/legado-kindle/assets/ui-font.ttf
mkdir -p /tmp/booktest
cat > /tmp/booktest/rich.txt <<'EOF'
楔子
　　山雨欲来风满楼，这是一个楔子。

序章
序章的正文，用来测试序章识别。

第一章 初见
　　林深见鹿，海蓝见鲸。深夜的图书馆里，只有一束昏黄的灯光落在旧书页上。“你在找什么？”她问。他没有回答，只是把手里那本《海洋与文明》翻到第一百二十三页。The quick brown fox jumps over the lazy dog and keeps running through the quiet forest until sunrise. Supercalifragilisticexpialidocious antidisestablishmentarianism internationalization.
　　“这本书很有意思，”她轻声说，“尤其是关于航海的部分，以及那些被遗忘的岛屿、港口和灯塔。”
第二章 远航
　　船队从港口出发，沿着海岸线向北航行。海面上风平浪静，偶尔有几只海鸥掠过船舷。Captain Ahab said: "Call me Ishmael, for this voyage will be extraordinary and unforgettable."
番外 后日谈
　　很多年以后，他们再次回到那座图书馆，发现一切都还和从前一样。
EOF
python3 - <<'PY'
open('/tmp/booktest/gbk.txt','wb').write('第一章 编码\n这是一段 GBK 编码的中文，用来验证解码是否正常。\n第二章 结束\n全书完。\n'.encode('gbk'))
html = '''<html><head><title>网页测试</title><style>p{color:red}</style></head><body>
<h1>第一章 海边的早晨</h1>
<p>清晨的阳光洒在沙滩上，&ldquo;今天是个好天气。&rdquo;她说。The morning sun shines on the beach, and the waves keep rolling in and in.</p>
<p>第二段文字&#65292;包含实体 &mdash; 破折号与省略号&hellip;&hellip;<br/>换行后的内容。</p>
<h2>第二章 夜晚</h2>
<p>夜幕降临，繁星点点，海风轻轻吹过。</p>
</body></html>'''
open('/tmp/booktest/rich.html','w',encoding='utf-8').write(html)
PY
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; mkdir -p /mnt/us/y023/data/inbox; rm -f /mnt/us/y023/data/inbox/*' </dev/null 2>&1 | tail -2
scp -O -q $KEY -P 2222 /tmp/booktest/rich.txt /tmp/booktest/gbk.txt /tmp/booktest/rich.html root@127.0.0.1:/mnt/us/y023/data/inbox/ </dev/null
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
scp -O -q $KEY -P 2222 "$FONT" root@127.0.0.1:/mnt/us/y023/data/ui-font.ttf </dev/null
timeout 90 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; echo ===SCAN===; ./legado-kindle --data /mnt/us/y023/data --scan; echo ===EPUB===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/books/sample.epub; echo ===TXT===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/books/sample.txt; echo ===RICH===; ./legado-kindle --data /mnt/us/y023/data --import /mnt/us/y023/data/inbox/rich.txt; echo ===LIB===; cat /mnt/us/y023/data/library.json' </dev/null 2>&1 | tail -120
