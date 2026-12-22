import hashlib, os
base=r'D:\deepseek\legado-kindle\legado-kindle-rs'
for f in ['Cargo.toml']+['src/'+x for x in sorted(os.listdir(os.path.join(base,'src')))]:
    print(hashlib.md5(open(os.path.join(base,f),'rb').read()).hexdigest(), f)
print('---legado')
base2=r'D:\deepseek\legado-kindle\legado-core'
for f in ['Cargo.toml','src/client.rs']:
    print(hashlib.md5(open(os.path.join(base2,f),'rb').read()).hexdigest(), f)