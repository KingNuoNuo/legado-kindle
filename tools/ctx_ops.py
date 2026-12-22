import re, os
base = os.path.join(r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf', '')
main = open(os.path.join(base,'kindle-legado'),'rb').read().decode('latin1')
worker = open(os.path.join(base,'kindle-worker'),'rb').read().decode('latin1')
print('== main op names ==')
ops = sorted(set(re.findall(r'\{\\?"op\\?":\\?"([a-z_0-9]+)', main)))
print(len(ops), ops)
print('== worker usage ctx ==')
i = worker.find('usage: kindle-worker')
print(worker[max(0,i-200):i+700])
print('== worker ops ==')
wops = sorted(set(re.findall(r'"op"\s*:\s*"([a-z_0-9]+)"', worker)))
print(len(wops), wops[:120])
print('== main truetype ctx ==')
for kw in ['truetype-engine','hinting-engine']:
    m = main.find(kw)
    if m>0: print(kw, '::', ''.join(c if 32<=ord(c)<127 else '.' for c in main[max(0,m-500):m+500])[:900])
print('== main layout-related strings ==')
for kw in ['body-layout','hyphen','justif','paragraph']:
    for m in list(re.finditer(re.escape(kw), main))[:2]:
        print(kw, '::', main[max(0,m.start()-150):m.start()+250].replace('\n',' ')[:400])