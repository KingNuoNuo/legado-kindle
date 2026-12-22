import re
p=r'D:\deepseek\legado-kindle\stock-jars\liblab126IGL.so.1.0'
d=open(p,'rb').read()
strs=[]
for m in re.finditer(rb'[\x20-\x7e]{3,}', d):
    s=m.group().decode('latin1')
    if s not in strs: strs.append(s)
for s in strs:
    if re.search(r'(?i)flash|sensitiv|auto|wipe|repair|debounce|accrue|accru|page|reagl|gcc|glrc|waveform|mode|epdc|property|lipc|/var|/etc|/sys|default|threshold|timer|interval', s) and len(s)<200:
        print(s)
