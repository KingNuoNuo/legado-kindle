import zipfile, os
p = r'D:\deepseek\legado-kindle\kindle-legado-0.7.1.zip'
z = zipfile.ZipFile(p)
bad = z.testzip()
names = z.namelist()
print('entries', len(names), 'bad', bad)
from collections import Counter
tops = Counter(n.split('/')[0] for n in names)
for k,v in tops.most_common(15): print(v, k)
print('--- first 25 ---')
for n in names[:25]: print(n)
tot = sum(i.file_size for i in z.infolist())
print('uncompressed total', tot)