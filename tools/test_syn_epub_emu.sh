#!/bin/bash
set -e
cat > /tmp/make_syn_epub.py <<'PY'
import zipfile, os
out = '/home/jinyu/syn.epub'
container = '''<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>'''
opf = '''<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="id">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:title>合成测试书</dc:title><dc:creator>测试作者</dc:creator><dc:language>zh-CN</dc:language>
 </metadata>
 <manifest>
  <item id="a" href="Text/a.xhtml" media-type="application/xhtml+xml"/>
  <item id="b" href="Text/b.xhtml" media-type="application/xhtml+xml"/>
  <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
 </manifest>
 <spine toc="ncx"><itemref idref="a"/><itemref idref="b"/></spine>
</package>'''
ncx = '''<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><head/><docTitle><text>合成测试书</text></docTitle>
<navMap>
 <navPoint id="n1" playOrder="1"><navLabel><text>第1章 起点</text></navLabel><content src="Text/a.xhtml#c1"/></navPoint>
 <navPoint id="n2" playOrder="2"><navLabel><text>第2章 继续</text></navLabel><content src="Text/a.xhtml#c2"/></navPoint>
</navMap></ncx>'''
a = '''<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>a</title></head><body>
<div><h1 id="c1">第1章 起点</h1><p>甲段落一。</p><p>甲段落二。</p></div>
<div><h1 id="c2">第2章 继续</h1><p>乙段落一。</p></div>
</body></html>'''
b = '''<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>b</title></head><body>
<h2>第3章 夜路</h2><p>丙一。</p>
<h2><span>第4章</span><br/>天明</h2><p>丁一。</p>
</body></html>'''
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as z:
    z.writestr('mimetype', 'application/epub+zip', compress_type=zipfile.ZIP_STORED)
    z.writestr('META-INF/container.xml', container)
    z.writestr('OEBPS/content.opf', opf)
    z.writestr('OEBPS/toc.ncx', ncx)
    z.writestr('OEBPS/Text/a.xhtml', a)
    z.writestr('OEBPS/Text/b.xhtml', b)
print('made', out, os.path.getsize(out))
PY
python3 /tmp/make_syn_epub.py
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o NoHostAuthenticationForLocalhost=yes"
MAIN=/home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'pkill -9 legado-kindle 2>/dev/null; pkill -9 legado-worker 2>/dev/null; rm -rf /mnt/us/y023/data_syn; mkdir -p /mnt/us/y023/data_syn; true' </dev/null 2>&1 | tail -1
scp -O -q $KEY -P 2222 "$MAIN" root@127.0.0.1:/mnt/us/y023/legado-kindle </dev/null
timeout 40 scp -O -q $KEY -P 2222 /home/jinyu/syn.epub root@127.0.0.1:/mnt/us/y023/syn.epub </dev/null
timeout 60 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/y023/legado-kindle; cd /mnt/us/y023; ./legado-kindle --data /mnt/us/y023/data_syn --import /mnt/us/y023/syn.epub 2>&1; echo rc=$?; F=$(ls /mnt/us/y023/data_syn/books/*/chapters.json | head -1); echo F=$F; grep -o "\"title\":\"[^\"]*\"" "$F"; echo ===TEXT===; head -c 900 "$F"' </dev/null 2>&1 | tail -30
