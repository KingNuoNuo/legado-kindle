import re, io
h = open(r'D:\deepseek\legado-kindle\tools\qqfile_page.html', encoding='utf-8', errors='replace').read()
for m in re.finditer(r'kindle-legado', h):
    s = max(0, m.start()-400); e = min(len(h), m.end()+600)
    print('@@@', m.start())
    print(h[s:e].replace('\n','\\n')[:1100])
print('=== scripts ===')
for m in re.finditer(r'<script[^>]*>', h): print(m.group(0)[:200], 'at', m.start())
print('=== window/file vars ===')
for kw in ['__INITIAL_STATE__','__NEXT_DATA__','__NUXT__','window.__','shareData','fileList','file_list','download_url','downloadUrl','file_name','fileName','share_id','shareId','svr_key','encrypt']:
    idx = [m.start() for m in re.finditer(re.escape(kw), h)]
    print(kw, len(idx), idx[:5])