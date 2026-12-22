import re
p=r'D:\deepseek\legado-kindle\stock-jars\liblab126IGL.so.1.0'
d=open(p,'rb').read()
strs=[m.group().decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{4,}', d)]
seen=[]
for s in strs:
    if s not in seen: seen.append(s)
print('strings', len(seen))
for s in seen:
    if re.search(r'(?i)gc16|gl16|reagl|waveform|refresh|update|partial|full|flash|ghost|clean|eink|mxcfb|ioctl|dither|du|a2|region|wait|temp', s):
        print(' ',s[:170])
