import hashlib
p=r'D:\deepseek\legado-kindle\dist\legado-kindle'
b=open(p,'rb').read()
print(len(b), hashlib.md5(b).hexdigest(), b.find(b'rect={}'), b.find(b'recover'))