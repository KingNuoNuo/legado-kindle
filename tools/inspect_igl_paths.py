import re
p=r'D:\deepseek\legado-kindle\stock-jars\liblab126IGL.so.1.0'
d=open(p,'rb').read()
strs=[m.group().decode('latin1') for m in re.finditer(rb'[\x20-\x7e]{3,}', d)]
for s in dict.fromkeys(strs):
    if any(k in s for k in ['/dev/','/sys/','/proc/','DISPLAY','XOpen','XDefault','fb0','fbdev','epdc','mxcfb','kgs','lipc']) and len(s)<200:
        print(repr(s))
