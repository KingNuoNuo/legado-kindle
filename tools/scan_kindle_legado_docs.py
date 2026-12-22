import os, re
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
for f in os.listdir(root):
    p = os.path.join(root, f)
    if os.path.isfile(p) and f.lower().endswith('.md'):
        b = open(p,'rb').read()
        for enc in ['utf-8','gbk']:
            try: t = b.decode(enc); break
            except: t = None
        if t is None: t = b.decode('utf-8','replace')
        print('=====', f, len(t))
        # print lines with relevant keywords
        for ln in t.splitlines():
            if re.search(r'epub|mobi|pdf|txt|umd|fb2|docx|rtf|解析|开源|自研|支持|格式|书籍|目录|封面|脚注|注释|排版|字体|ces|opencc|mupdf|libmobi|legado', ln, re.I):
                print(' ', ln[:220])
