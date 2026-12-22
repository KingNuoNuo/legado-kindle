import struct
def cmap(path):
    d=open(path,'rb').read(); n=struct.unpack('>H',d[4:6])[0]; t={}
    for i in range(n):
        tag,cs,off,ln=struct.unpack('>4sIII',d[12+i*16:12+i*16+16]); t[tag.decode('latin1')]=(off,ln)
    off,ln=t['cmap']; cm=d[off:off+ln]; m=struct.unpack('>H',cm[2:4])[0]; cps=set()
    for i in range(m):
        pid,eid,so=struct.unpack('>HHI',cm[4+i*8:12+i*8]); fmt=struct.unpack('>H',cm[so:so+2])[0]
        if fmt==4:
            sx=struct.unpack('>H',cm[so+6:so+8])[0]; seg=sx//2
            ends=struct.unpack('>%dH'%seg,cm[so+14:so+14+sx]); starts=struct.unpack('>%dH'%seg,cm[so+16+sx:so+16+2*sx])
            for s,e in zip(starts,ends):
                if s!=0xFFFF:
                    for c in range(s,min(e,0xFFFE)+1): cps.add(c)
        elif fmt==12:
            ng=struct.unpack('>I',cm[so+12:so+16])[0]
            for g in range(ng):
                s,e,_=struct.unpack('>III',cm[so+16+g*12:so+28+g*12])
                for c in range(s,e+1): cps.add(c)
    return cps
emo=cmap(r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\noto\NotoEmoji.ttf')
pu=cmap(r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf')
tests={'gear':0x2699,'search':0x1F50D,'folder':0x1F4C1,'trash':0x1F5D1,'star':0x2B50,'menu':0x2630,'pencil':0x270E,'bookmark':0x1F516,'down':0x2B07,'back':0x2039,'fwd':0x203A,'cloud':0x2601,'book':0x1F4D6,'list':0x1F4CB,'arrow':0x2192,'eq':0x2261,'dots':0x22EF,'check':0x2713,'cross':0x2715,'info':0x2139,'warn':0x26A0,'wifi':0x1F4F6,'battery':0x1F50B,'speaker':0x1F50A,'moon':0x1F319,'sun':0x2600,'home':0x2302}
for k,c in tests.items():
    print(k, hex(c), 'emoji' if c in emo else '-', 'puhui' if c in pu else '-')
