import re, os
root = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1'
for dp, dn, fn in os.walk(root):
    for f in fn:
        p = os.path.join(dp, f)
        if os.path.getsize(p) > 30_000_000: continue
        try: d = open(p, 'rb').read()
        except: continue
        for kw in [b'flMaxIntensity', b'flWarmth', b'flWarm', b'frontlight', b'Frontlight']:
            if kw in d:
                print(os.path.relpath(p, root), kw.decode(), d.count(kw))
p = os.path.join(root, 'kindle-legado', 'bin', 'kindlehf', 'kindle-legado')
d = open(p, 'rb').read()
for kw in [b'flMaxIntensity', b'flIntensity']:
    for m in re.finditer(re.escape(kw), d):
        i = m.start()
        seg = d[max(0,i-500):i+500]
        # print printable runs >= 3
        runs = re.findall(rb'[\x20-\x7e]{3,}', seg)
        print('====', kw.decode(), i)
        print(b' | '.join(runs).decode('ascii')[:1600])
