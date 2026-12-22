import glob, re, os
imports=[]
for p in glob.glob(r'D:\deepseek\legado-kindle\tools\*'):
    if os.path.isdir(p): continue
    if not p.lower().endswith(('.py','.sh','.md','.txt')): continue
    try: txt=open(p,encoding='utf-8',errors='replace').read()
    except: continue
    for m in re.finditer(r'(?:ssh|scp)[^\n]*', txt):
        line=m.group().strip()
        if '127.0.0.1' in line or '10.0.0.210' in line or '10.0.0.238' in line:
            continue
        if 'root@' in line or re.search(r'\b\d+\.\d+\.\d+\.\d+\b', line):
            print(os.path.basename(p), '::', line[:180])
