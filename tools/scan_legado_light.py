import re, os
paths = [
 r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado',
 r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\fb-session',
 r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\framework-session',
 r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\start.sh',
]
for p in paths:
    if not os.path.isfile(p): print('missing', p); continue
    d = open(p, 'rb').read()
    print('====', os.path.basename(p), len(d))
    for kw in [b'flIntensity', b'flWarmth', b'frontlight', b'brightness', b'Brightness', b'lipc-set-prop', b'com.lab126.powerd', b'sys/class/backlight']:
        idxs = [m.start() for m in re.finditer(re.escape(kw), d)][:6]
        if idxs:
            print(' ', kw.decode(), len(re.findall(re.escape(kw), d)))
            for i in idxs[:2]:
                seg = d[max(0,i-100):i+180]
                txt = re.sub(rb'[^\x20-\x7e]', b'.', seg).decode('ascii')
                print('    ', txt[:260])
