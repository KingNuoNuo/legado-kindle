import tarfile
t=tarfile.open(r'D:\deepseek\legado-kindle\dist\kpm\legado-kindle_0.2.6_kindlehf.kpkg')
for m in t.getmembers(): print(oct(m.mode), m.size, m.name)