import os, re, struct
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
kws = ['quickjs','QuickJS','duktape','jerry','mujs','v8','node','hermes','sqlite','SQLite','curl','openssl','OpenSSL','mbedtls','freetype','FreeType','harfbuzz','fribidi','libpng','libjpeg','zlib','inflate','deflate','minizip','mupdf','MuPDF','pdf','PDF','libwebp','stb_image','tinyxml','expat','libxml','pugixml','fontconfig','libusb','libev','libuv','epoll','libevent','pcre','utf8','icu','WebKit','JavaScriptCore','WebView','chromium','CEF','wkhtml','html','HTML','css','CSS','lua','Lua','glib','GObject','SDL','raylib','lvgl','LVGL','nanovg','cairo','Skia','skia','harfbuzz','rust','panic','tokio','hyper','reqwest']
def elf_info(data):
    # 32-bit LE ELF
    e_shoff = struct.unpack('<I', data[32:36])[0]; e_shentsize=struct.unpack('<H', data[46:48])[0]; e_shnum=struct.unpack('<H', data[48:50])[0]; e_shstrndx=struct.unpack('<H', data[50:52])[0]
    secs=[]
    for i in range(e_shnum):
        off=e_shoff+i*e_shentsize
        name,typ,flags,addr,offset,size,link,info,align,entsize = struct.unpack('<IIIIIIIIII', data[off:off+40])
        secs.append((name,typ,flags,offset,size,link))
    shstr = secs[e_shstrndx]
    def nm(o):
        end=data.index(b'\x00', shstr[3]+o); return data[shstr[3]+o:end].decode('latin1')
    out=[]
    for s in secs:
        n=nm(s[0])
        if n in ('.dynstr','.rodata','.comment'): out.append((n,s[3],s[4]))
        if n=='.dynamic': dyn=(s[3],s[4])
        if n=='.dynstr': dynstr=(s[3],s[4])
    needed=[]
    if 'dyn' in locals() and 'dynstr' in locals():
        o=0
        while o < dyn[1]:
            tag,val = struct.unpack('<iI', data[dyn[0]+o:dyn[0]+o+8]); o+=8
            if tag==0: break
            if tag==1:
                end=data.index(b'\x00', dynstr[0]+val); needed.append(data[dynstr[0]+val:end].decode('latin1'))
    return needed
for f in ['kindle-legado','kindle-worker','kindle-pages','kindle-mobi','screen-refresh','device-info']:
    fp=os.path.join(base,f); data=open(fp,'rb').read()
    print('=========', f, len(data))
    try: print('NEEDED:', elf_info(data))
    except Exception as e: print('elf err', e)
    low=data.lower()
    hits={}
    for k in kws:
        c=len(re.findall(re.escape(k.lower().encode()), low))
        if c: hits[k]=c
    print('KEYWORDS:', hits)