import struct, os
def cmap_codepoints(path):
    d = open(path,'rb').read()
    num = struct.unpack('>H', d[4:6])[0]
    tables = {}
    for i in range(num):
        tag, cs, off, ln = struct.unpack('>4sIII', d[12+i*16:12+i*16+16])
        tables[tag.decode('latin1')] = (off, ln)
    off, ln = tables['cmap']
    cm = d[off:off+ln]
    n = struct.unpack('>H', cm[2:4])[0]
    cps = set()
    for i in range(n):
        pid, eid, so = struct.unpack('>HHI', cm[4+i*8:12+i*8])
        fmt = struct.unpack('>H', cm[so:so+2])[0]
        if fmt == 4:
            segx2 = struct.unpack('>H', cm[so+6:so+8])[0]
            seg = segx2//2
            ends = struct.unpack('>%dH'%seg, cm[so+14:so+14+segx2])
            starts = struct.unpack('>%dH'%seg, cm[so+16+segx2:so+16+2*segx2])
            for s,e in zip(starts,ends):
                if s==0xFFFF: continue
                for c in range(s, min(e,0xFFFE)+1): cps.add(c)
        elif fmt == 12:
            ng = struct.unpack('>I', cm[so+12:so+16])[0]
            for g in range(ng):
                s,e,_ = struct.unpack('>III', cm[so+16+g*12:so+28+g*12])
                for c in range(s,e+1): cps.add(c)
    return cps
for f in [r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\AlibabaPuHuiTi-3-55-Regular.ttf', r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\LXGWWenKai-Regular.ttf', r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts\noto\NotoEmoji.ttf']:
    try:
        cps = cmap_codepoints(f)
        pua = [c for c in cps if 0xE000<=c<=0xF8FF]
        sym = sorted(c for c in cps if 0x2000<=c<=0x2BFF or 0x1F000<=c<=0x1FAFF)
        print(os.path.basename(f), 'total', len(cps), 'pua', len(pua), [hex(c) for c in pua[:30]])
        print('  sym sample', [chr(c) for c in sym[:60]])
    except Exception as e:
        print(f, 'ERR', e)
