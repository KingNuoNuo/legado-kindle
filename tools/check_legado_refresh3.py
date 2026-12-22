import re
p=r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
data=open(p,'rb').read()
for off in [0x39054, 0x3e5f5, 0x1c02b]:
    print('=== offset',hex(off),'===')
    seg=data[max(0,off-250):off+450]
    # print utf8 strings >=2 chars
    txt=seg.decode('utf-8','ignore')
    tokens=re.findall(r'[\u4e00-\u9fff][\u4e00-\u9fff0-9A-Za-z（）()／/：:、，。·\-]*', txt)
    for t in tokens: print('  ',t)
# find all strings with full-refresh/ghost keywords
strs=[(m.start(), m.group().decode('utf-8','ignore')) for m in re.finditer(rb'(?:[\xe4-\xe9][\x80-\xbf]{2}){1,}', data)]
kws=['全刷','闪烁','残影','局部刷新','刷新频率','刷新模式','翻页','整页']
for off,s in strs:
    if any(k in s for k in kws):
        print(hex(off), repr(s[:100]))
