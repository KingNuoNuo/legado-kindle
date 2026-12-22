import re, os
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
def strings(fp, minlen=6):
    data=open(fp,'rb').read()
    return data, [m.group(0).decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{%d,}'%minlen, data)]
for f in ['kindle-legado','kindle-worker','kindle-pages']:
    data, strs = strings(os.path.join(base,f), 6)
    print('##########', f, 'strings', len(strs))
    # section names
    for kw in ['.symtab','.debug_info','.debug_line']:
        print(' has', kw, kw.encode() in data)
    if f=='kindle-legado':
        for kw in ['lua','Lua','WebView','CEF','html','HTML','css','CSS','freetype','FreeType','curl','zlib']:
            ms=[s for s in strs if kw in s]
            print('## KW', kw, len(ms))
            for s in ms[:12]: print('   ', s[:180])
    if f=='kindle-worker':
        for kw in ['quickjs','QuickJS','tokio','reqwest','rustls','rustc','sqlite3_libversion','SQLite version','WebView','CEF','creep','webrender','servo','html5ever','cssparser','scraper','boa']:
            ms=[s for s in strs if kw.lower() in s.lower()]
            print('## KW', kw, len(ms))
            for s in ms[:6]: print('   ', s[:180])
    if f=='kindle-pages':
        for kw in ['mupdf','MuPDF','WebKit','CEF','PIL','libpng','jpeg','harfbuzz','freetype','pdf']:
            ms=[s for s in strs if kw.lower() in s.lower()]
            print('## KW', kw, len(ms))
            for s in ms[:5]: print('   ', s[:160])