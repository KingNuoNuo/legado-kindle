import hashlib
p=r'D:\deepseek\legado-kindle\dist\legado-kindle'
b=open(p,'rb').read()
print(len(b), hashlib.md5(b).hexdigest())
for kw in ['继续阅读','最近阅读','书架','发现','我的']:
    print(kw, kw.encode('utf-8') in b)