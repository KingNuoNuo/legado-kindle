mkdir -p /home/jinyu/samples
cat > /home/jinyu/samples/gen.py <<'PY'
# -*- coding: utf-8 -*-
import zipfile, os
txt = """《测试小说》 作者：测试作者

序章 开始
这是一段中文测试文本，用来验证原生阅读器的排版、翻页和触摸操作。Kindle 越狱后可以直接运行 ARMv7 原生程序，不依赖 KUAL，也不使用浏览器。

第一章 初入江湖
夜色如墨，山风带着松涛声掠过屋檐。少年握紧手中的旧书，书页泛黄，却记载着失传已久的剑法。他翻开第一页，只见一行小字：心静则明，剑随意动。
他深吸一口气，按照书中所述调整呼吸，一股暖流自丹田升起，沿经脉缓缓流转。远处传来更鼓声，已是三更时分。
“从今日起，我便不再是那个任人欺辱的少年了。”他低声说道，目光坚定如铁。

第二章 风起云涌
三日后，江湖上传来消息：青城派掌门失踪，各大门派齐聚洛阳，共商对策。少年背上行囊，踏上了前往洛阳的路。
一路上，他遇到了形形色色的人：有行商走贩，有江湖侠客，也有心怀叵测的宵小之徒。每到一处，他都细心观察，将书中所学与眼前所见一一印证。
傍晚时分，他终于在洛阳城外的一家客栈落脚。客栈里人声鼎沸，关于青城派的传闻此起彼伏。

第三章 洛阳风云
洛阳城繁华似锦，街道两旁店铺林立。少年穿过人群，来到一座气派非凡的宅院前。门前石狮威严，匾额上写着“武林盟”三个大字。
他递上拜帖，不多时便被引入大厅。厅内 already 坐着数位成名已久的高手，见他年纪轻轻，不免露出轻视之色。
少年不卑不亢，抱拳行礼：“在下慕名而来，愿为江湖出一份力。”
"""
open('/home/jinyu/samples/sample.txt','w',encoding='utf-8').write(txt)

opf = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="id" version="3.0">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:identifier id="id">urn:uuid:test-001</dc:identifier>
  <dc:title>测试小说 EPUB</dc:title>
  <dc:creator>测试作者</dc:creator>
  <dc:language>zh-CN</dc:language>
 </metadata>
 <manifest>
  <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
  <item id="c1" href="chapter1.xhtml" media-type="application/xhtml+xml"/>
  <item id="c2" href="chapter2.xhtml" media-type="application/xhtml+xml"/>
 </manifest>
 <spine>
  <itemref idref="c1"/>
  <itemref idref="c2"/>
 </spine>
</package>"""
nav = """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>目录</title></head><body>
<nav epub:type="toc"><ol><li><a href="chapter1.xhtml">第一章 山雨欲来</a></li><li><a href="chapter2.xhtml">第二章 剑出华山</a></li></ol></nav>
</body></html>"""
c1 = """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>第一章</title><style>p{color:red}</style></head><body>
<h1>第一章 山雨欲来</h1>
<p>清晨的雾气笼罩着山谷，远处的山峰若隐若现。少年推开木门，看见院中老槐树下站着一位白发老人。</p>
<p>“你终于来了。”老人转过身来，手中握着一柄古朴长剑。剑鞘上刻着繁复的纹路，隐约可见“华山”二字。</p>
<p>少年心中一震，想起父亲临终前的嘱托：若遇白发持剑之人，务必以礼相待。</p>
</body></html>"""
c2 = """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>第二章</title></head><body>
<h1>第二章 剑出华山</h1>
<p>山路崎岖，两侧古木参天。少年跟在老人身后，一步一步向山顶走去。晨光透过树叶洒下斑驳光影，山风送来阵阵松香。</p>
<p>行至半山腰，老人忽然停下脚步，将长剑横在身前：“今日便教你第一式——起手式。”</p>
<p>少年凝神静气，双手接过长剑。剑身冰凉，却仿佛有生命一般，在他掌中微微颤动。</p>
</body></html>"""
container = """<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"""
with zipfile.ZipFile('/home/jinyu/samples/sample.epub','w') as z:
    z.writestr('mimetype','application/epub+zip',compress_type=zipfile.ZIP_STORED)
    z.writestr('META-INF/container.xml',container)
    z.writestr('OEBPS/content.opf',opf)
    z.writestr('OEBPS/nav.xhtml',nav)
    z.writestr('OEBPS/chapter1.xhtml',c1)
    z.writestr('OEBPS/chapter2.xhtml',c2)
print('samples created')
PY
python3 /home/jinyu/samples/gen.py
ls -lh /home/jinyu/samples
cd /home/jinyu/eink-emulator
KEY="-i build/ssh/id_ed25519 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null"
timeout 10 ssh $KEY -p 2222 root@127.0.0.1 'mkdir -p /mnt/us/legado-kindle /mnt/us/books /mnt/us/booksources' 2>&1 | tail -2
scp -O -q $KEY -P 2222 /home/jinyu/legado-kindle-rs/target/armv7-unknown-linux-gnueabihf/release/legado-kindle root@127.0.0.1:/mnt/us/legado-kindle/legado-kindle
scp -O -q $KEY -P 2222 /home/jinyu/samples/sample.txt /home/jinyu/samples/sample.epub root@127.0.0.1:/mnt/us/books/
timeout 20 ssh $KEY -p 2222 root@127.0.0.1 'chmod +x /mnt/us/legado-kindle/legado-kindle; cd /mnt/us; ./legado-kindle/legado-kindle --data /mnt/us/legado-kindle --import /mnt/us/books/sample.txt; ./legado-kindle/legado-kindle --data /mnt/us/legado-kindle --import /mnt/us/books/sample.epub; echo LIST:; ./legado-kindle/legado-kindle --data /mnt/us/legado-kindle --list' 2>&1 | tail -20