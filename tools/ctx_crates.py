import re, os
base = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf'
w = open(os.path.join(base,'kindle-worker'),'rb').read().decode('latin1')
paths = sorted(set(re.findall(r'[A-Za-z0-9_\-/\.]+(?:crates|examples|src)/[A-Za-z0-9_\-/\.]+\.rs', w)))
noncargo = [p for p in paths if '/cargo/' not in p]
print('non-cargo rs paths:', len(noncargo))
for p in noncargo[:80]: print(' ', p)
crates = sorted(set(re.findall(r'/crates/([A-Za-z0-9_\-]+)/', w)))
print('crates:', crates)
# list top-level cargo registry crates mentioned
reg = sorted(set(re.findall(r'/cargo/registry/([A-Za-z0-9_\-]+)-[0-9]', w)))
print('registry count', len(reg))
interesting = [r for r in reg if any(k in r for k in ['quick','js','html','css','select','scraper','serde','sqlite','rusqlite','reqwest','tokio','axum','hyper','rustls','ring','image','zip','encoding','chardet','regex','epub','pdf','mobi','html5ever','markup5ever','kuchiki','xml','calamine'])]
print('interesting:', interesting)
# Chinese utf-8 strings around WebView in main
m = open(os.path.join(base,'kindle-legado'),'rb').read()
t = m.decode('utf-8','ignore')
for kw in ['WebView']:
    for mm in list(re.finditer(kw, t))[:8]:
        print('CHINESE CTX:', repr(t[max(0,mm.start()-80):mm.start()+80]))