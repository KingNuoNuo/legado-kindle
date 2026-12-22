import re
p=r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\screen-refresh'
d=open(p,'rb').read()
# section .rodata off 0x590 vma 0x10590
def va(off): return off - 0x590 + 0x10590
for needle in [b'eink present clean=', b'reader full refresh pages=', b'eink menu restore GC16', b'GC16_FAST\x00', b'GC16\x00', b'DU\x00', b'A2\x00', b'stock refresh mode=partial', b'mxcfb wait']:
    pos=0
    while True:
        i=d.find(needle,pos)
        if i<0: break
        print(needle, hex(i), hex(va(i)) if 0x590<=i<0x590+0x1af8 else 'not rodata')
        pos=i+1
