import re
p=r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
data=open(p,'rb').read()
# find offset of key format
i=data.find(b'eink present clean=')
print('offset', i)
print(repr(data[i-1000:i+1800]))
print('--- Chinese refresh strings ---')
strs=[(m.start(), m.group().decode('utf-8','ignore')) for m in re.finditer(rb'(?:[\xe4-\xe9][\x80-\xbf]{2}){2,}', data)]
keys=['刷新','残影','墨','重绘','页面','每','模式','波形','局部','全','闪','清']
for off,s in strs:
    if any(k in s for k in ['刷新','残影','波形','重绘','局部','全刷','清屏','闪烁','页刷新','刷新页']):
        print(hex(off), s[:120])
