import re, os
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
# all files
for dp,dn,fn in os.walk(root):
    if '__MACOSX' in dp: continue
    for f in fn:
        if f.lower().endswith(('.svg','.png','.jpg','.jpeg','.webp','.ttf','.otf','.ttc','.json','.lua','.js','.html')):
            fp=os.path.join(dp,f)
            print(os.path.relpath(fp,root), os.path.getsize(fp))
print('---- svg-related strings in kindle-legado')
p = os.path.join(root, r'kindle-legado\bin\kindlehf\kindle-legado')
data = open(p,'rb').read()
for kw in [b'svg',b'SVG',b'nanosvg',b'viewBox',b'stroke-width',b'stroke-linecap',b'fill-rule',b'lucide',b'feather',b'<path',b'M12 ',b'M12,',b'svg_path',b'iconv']:
    print(kw, data.count(kw))
# search context around 'path rect circle'
i = data.find(b'path rect circle')
print(repr(data[i-500:i+800]))
