import re, os, struct
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
def secs_names(fp):
    data=open(fp,'rb').read()
    e_shoff=struct.unpack('<I', data[32:36])[0]; es=struct.unpack('<H', data[46:48])[0]; n=struct.unpack('<H', data[48:50])[0]; si=struct.unpack('<H', data[50:52])[0]
    raw=[struct.unpack('<IIIIIIIIII', data[e_shoff+i*es:e_shoff+i*es+40]) for i in range(n)]
    shs=raw[si]
    def nm(o):
        end=data.index(b'\x00', shs[4]+o); return data[shs[4]+o:end].decode('latin1')
    return data, [(nm(s[0]), s[4], s[5]) for s in raw]
for f in ['kindle-legado','kindle-pages','kindle-worker','kindle-mobi']:
    fp=os.path.join(base,f); data, secs = secs_names(fp)
    print('####', f, [ (n,sz) for n,sz,_ in secs if sz>0][:24])
    for n,sz,off in secs:
        if n == '.comment': print('  comment:', data[off:off+sz][:300])
    strs=[m.group(0).decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{5,}', data)]
    def show(kws, limit=6):
        for kw in kws:
            ms=[s for s in strs if kw.lower() in s.lower()]
            if ms: print('  KW', kw, len(ms), '::', [x[:120] for x in ms[:limit]])
    if f=='kindle-legado':
        show(['stb','truetype','ttf','otf','hinting','glyph','cursor','blit','gray','dither','halftone','waveform','mxcfb','touch','gpio','evdev','autoreload','osd','libc','musl','glibc','zig','clang','panic','malloc','jemalloc','mimalloc'],4)
        print('   version strings:', [s for s in strs if re.search(r'kindle-legado|0\.7\.1', s)][:10])
    if f=='kindle-pages':
        show(['litehtml','gumbo','lexbor','libxml','nanosvg','plutosvg','resvg','pixman','cairo','raqm','fz_','artifex','mupdf','pdf_load','xhtml','epub','svg','css','layout','clang','GCC','musl','glibc','stb','miniz','opencc','icu'],4)
        print('   libc-ish:', [s for s in strs if re.search(r'GLIBC_|musl|ld-linux', s)][:8])
    if f=='kindle-worker':
        show(['boa_engine','v8','deno','node','javascriptcore','quickjs','rquickjs','lexbor','lol_html','kuchiki','tendril','axum','hyper','reqwest','tokio','rusqlite','libsqlite3','openssl','rustls','ring'],4)
    if f=='kindle-mobi':
        show(['kindle','mobi','azw','palm','huff','pdb','utf8','html'],6)