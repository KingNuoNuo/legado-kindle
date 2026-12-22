p=r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\screen-refresh'
d=open(p,'rb').read()
for off in [0x7c0,0x80e,0x861,0x791,0x1111e]:
    s=d[off:off+80].split(b'\x00')[0]
    print(hex(off), s)
