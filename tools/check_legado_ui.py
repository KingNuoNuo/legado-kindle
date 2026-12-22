import re, os
base=r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado'
fp=os.path.join(base,'bin','kindlehf','kindle-legado')
d=open(fp,'rb').read()
strs=[m.group(0).decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{4,}', d)]
print('png sigs', d.count(b'\x89PNG'), 'jpg', d.count(b'\xff\xd8\xff'), 'svg text', d.count(b'<svg'))
for kw in ['LXGW','Alibaba','PuHuiTi','NotoEmoji','Noto','WenKai','font','icon','Icon','icon-','menu-','search','back','arrow','chevron','cover','.ttf','.otf','.ttc','.png','.svg']:
    ms=[s for s in strs if kw in s]
    print('KW', kw, len(ms), [x[:110] for x in ms[:8]])
print('--- assets files ---')
for dp,dn,fn in os.walk(r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\fonts'):
    for f in fn: print(os.path.join(dp,f).replace(r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\',''), os.path.getsize(os.path.join(dp,f)))
for dp,dn,fn in os.walk(os.path.join(base,'assets')):
    for f in fn: print(f, os.path.getsize(os.path.join(dp,f)))