import zipfile, re
p = r"""C:\Users\svp\.minimax\v2\assets\2026\12\18\23-47-23-752-asset_20261218-234723-752_8dba72711fee_537621e2-极品公子 (烽火戏诸侯) (z-library.sk, 1lib.sk, z-lib.sk).epub"""
z = zipfile.ZipFile(p)
opf = z.read("OEBPS/content.opf").decode("utf-8","replace")
for kw in ["creator","author","烽火","极品公子"]:
    idxs = [m.start() for m in re.finditer(kw, opf, re.I)][:5]
    print(kw, len(re.findall(kw, opf, re.I)), [opf[max(0,i-60):i+80].replace("\n"," ") for i in idxs[:2]])
for n in ["OEBPS/Text/part2.xhtml","OEBPS/Text/part3.xhtml","OEBPS/Text/juan2.xhtml","OEBPS/Text/Chapter3.xhtml"]:
    s = z.read(n).decode("utf-8","replace")
    body = s[s.find("<body"):]
    print("=====", n, len(s)); print(body[:700].replace("\n"," "))
