#!/usr/bin/env python3
from PIL import Image, ImageDraw, ImageFont
import zipfile, io, os, textwrap

OUT = os.path.join(os.path.dirname(__file__), '..', 'dist', 'test_epub')
os.makedirs(OUT, exist_ok=True)

def font(sz):
    for p in [r'C:\Windows\Fonts\arialbd.ttf', r'C:\Windows\Fonts\arial.ttf']:
        if os.path.exists(p):
            try: return ImageFont.truetype(p, sz)
            except Exception: pass
    return ImageFont.load_default()

def gradient(w, h, top, bottom):
    im = Image.new('L', (w, h), 255)
    d = ImageDraw.Draw(im)
    for y in range(h):
        v = int(top + (bottom - top) * y / max(1, h - 1))
        d.line([(0, y), (w, y)], fill=v)
    return im

def save_jpg(im, name, q=88):
    path = os.path.join(OUT, name)
    im.convert('L').save(path, 'JPEG', quality=q)
    return path

# cover 600x900
cov = gradient(600, 900, 60, 235)
d = ImageDraw.Draw(cov)
d.rectangle([36, 48, 564, 852], outline=0, width=8)
d.rectangle([64, 80, 536, 200], fill=0)
d.text((95, 107), 'INK LINE', fill=255, font=font(54))
d.text((95, 175), 'EPUB COVER', fill=255, font=font(30))
d.line([(80, 640), (520, 640)], fill=0, width=4)
d.text((100, 700), 'REAL COVER TEST', fill=0, font=font(34))
save_jpg(cov, 'cover.jpg')

# landscape image1 900x520
im1 = gradient(900, 520, 240, 160)
d = ImageDraw.Draw(im1)
d.rectangle([20, 20, 880, 500], outline=0, width=6)
d.ellipse([70, 90, 330, 350], fill=30)
d.rectangle([380, 100, 820, 200], fill=80)
d.rectangle([380, 240, 760, 310], fill=120)
d.text((390, 365), 'FIGURE 1 - LANDSCAPE', fill=255, font=font(32))
d.text((100, 150), 'IMG', fill=255, font=font(80))
save_jpg(im1, 'img1.jpg')

# portrait image2 500x760
im2 = gradient(500, 760, 230, 80)
d = ImageDraw.Draw(im2)
d.rectangle([24, 24, 476, 736], outline=255, width=6)
for i in range(7):
    d.rectangle([70, 110 + i * 70, 430, 140 + i * 70], fill=255 if i % 2 == 0 else 20)
d.text((86, 620), 'FIGURE 2 PORTRAIT', fill=255, font=font(34))
save_jpg(im2, 'img2.jpg')

# small png icon
ic = gradient(240, 240, 220, 190)
d = ImageDraw.Draw(ic)
d.rectangle([20, 20, 220, 220], outline=0, width=5)
d.polygon([(40, 200), (120, 70), (200, 200)], fill=40)
ic.save(os.path.join(OUT, 'icon.png'), 'PNG')

# sidecar cover for TXT
sc = gradient(420, 630, 50, 230)
d = ImageDraw.Draw(sc)
d.rectangle([24, 24, 396, 606], outline=0, width=6)
d.text((66, 250), 'TXT SIDECAR', fill=0, font=font(44))
d.text((66, 320), 'COVER', fill=0, font=font(54))
d.text((66, 430), 'LOCAL FILE', fill=40, font=font(28))
sc.save(os.path.join(OUT, 'sidecar_book.jpg'), 'JPEG', quality=90)

ch1 = """<html xmlns="http://www.w3.org/1999/xhtml"><head><title>第1章 图文混排</title><style>p{margin:0}</style></head><body>
<h1>第1章 图文混排</h1>
<p>清晨的雾气还没有散去，山谷里的石阶已经被露水打湿。林间的风带着松木的气味，吹过旧书页一样的屋顶。</p>
<p>这一段之后应当出现第一张内嵌图片。</p>
<img src="../Images/img1.jpg" alt="figure one"/>
<p>图片下方的正文继续排布。读者可以轻扫翻页，也可以点击屏幕中央唤出排版与亮度工具栏。</p>
<p>第二段文字用来检验图片之后的段落间距、两端对齐与首行缩进是否正常。</p>
<p>第三段文字继续填充页面，确保图片与文字在分页时不会被拆开，也不会互相覆盖。</p>
<img src="../Images/icon.png" alt="small icon"/>
<p>小图之后还有最后一段正文，用于确认多张图片在同一个章节中按顺序出现。</p>
</body></html>"""

ch2 = """<html xmlns="http://www.w3.org/1999/xhtml"><head><title>第2章 第二张图</title></head><body>
<h1>第2章 第二张图</h1>
<p>第二章打开时应当看到竖版图片，它来自嵌套目录下的 JPEG 资源。</p>
<img src="../Images/img2.jpg" alt="figure two"/>
<p>竖图之后的文字。EPUB 内嵌图片会按版心宽度等比缩放，过高的图片自动限制高度并占满多行。</p>
</body></html>"""

container = """<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
 <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"""
opf = """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:identifier id="bookid">urn:uuid:cover-image-test-001</dc:identifier>
  <dc:title>图文混排测试书</dc:title>
  <dc:creator>测试作者</dc:creator>
  <dc:language>zh-CN</dc:language>
  <meta name="cover" content="cover-img"/>
 </metadata>
 <manifest>
  <item id="cover-img" href="Images/cover.jpg" media-type="image/jpeg" properties="cover-image"/>
  <item id="img1" href="Images/img1.jpg" media-type="image/jpeg"/>
  <item id="img2" href="Images/img2.jpg" media-type="image/jpeg"/>
  <item id="icon" href="Images/icon.png" media-type="image/png"/>
  <item id="ch1" href="Text/ch1.xhtml" media-type="application/xhtml+xml"/>
  <item id="ch2" href="Text/ch2.xhtml" media-type="application/xhtml+xml"/>
 </manifest>
 <spine><itemref idref="ch1"/><itemref idref="ch2"/></spine>
</package>"""
ncx = """<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap>
<navPoint id="n1" playOrder="1"><navLabel><text>第1章 图文混排</text></navLabel><content src="Text/ch1.xhtml"/></navPoint>
<navPoint id="n2" playOrder="2"><navLabel><text>第2章 第二张图</text></navLabel><content src="Text/ch2.xhtml"/></navPoint>
</navMap></ncx>"""

epub = os.path.join(OUT, 'cover_img_test.epub')
with zipfile.ZipFile(epub, 'w') as z:
    z.writestr('mimetype', 'application/epub+zip', compress_type=zipfile.ZIP_STORED)
    z.writestr('META-INF/container.xml', container, compress_type=zipfile.ZIP_DEFLATED)
    z.writestr('OEBPS/content.opf', opf)
    z.writestr('OEBPS/toc.ncx', ncx)
    z.writestr('OEBPS/Text/ch1.xhtml', ch1)
    z.writestr('OEBPS/Text/ch2.xhtml', ch2)
    for nm in ['cover.jpg', 'img1.jpg', 'img2.jpg', 'icon.png']:
        z.write(os.path.join(OUT, nm), 'OEBPS/Images/' + nm)

side_txt = os.path.join(OUT, 'sidecar_book.txt')
with open(side_txt, 'w', encoding='utf-8') as f:
    f.write('第1章 侧封测试\n' + ('这是一本带同名封面图的小说。\n' * 18) + '全文完。\n')
print('generated', epub, os.path.getsize(epub))
