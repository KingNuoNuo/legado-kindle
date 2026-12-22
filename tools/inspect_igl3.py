import re
p=r'D:\deepseek\legado-kindle\stock-jars\liblab126IGL.so.1.0'
d=open(p,'rb').read()
# dump strings with offsets around key names
strs=[(m.start(), m.group().decode('latin1')) for m in re.finditer(rb'[\x20-\x7e]{3,}', d)]
for i,(off,s) in enumerate(strs):
    if s in ('FLASH_MODE','FAST_MODE','SENSITIVITY_MODE','readerSensitivityMode','flashpages','flashfastpages','flashnext','sensitivity_direction','sensDebounce','readerTimer','wipeSpeed'):
        print('===',s,'offset',hex(off),'===')
        for o2,s2 in strs[max(0,i-4):i+14]:
            print('   ',hex(o2),repr(s2[:120]))
# all strings containing 'eink' or 'lab126' or 'com.' short
print('=== prop-like ===')
for off,s in strs:
    if ('com.lab126' in s or '/var/local' in s or s.startswith('eink') or 'sensitivity' in s.lower() or 'flashmode' in s.lower()) and len(s)<160:
        print(hex(off), repr(s))
