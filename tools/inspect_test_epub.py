import zipfile, re, sys, os
p = r"""C:\Users\svp\.minimax\v2\assets\2026\12\18\23-47-23-752-asset_20261218-234723-752_8dba72711fee_537621e2-极品公子 (烽火戏诸侯) (z-library.sk, 1lib.sk, z-lib.sk).epub"""
print("exists", os.path.isfile(p), os.path.getsize(p))
z = zipfile.ZipFile(p)
names = z.namelist()
print("entries", len(names), "uncompressed", sum(i.file_size for i in z.infolist()))
for n in names[:30]: print(" ", n, z.getinfo(n).file_size)
cont = z.read("META-INF/container.xml").decode("utf-8","replace") if "META-INF/container.xml" in names else ""
print("container:", cont[:300].replace("\n"," "))
m = re.search(r'full-path="([^"]+)"', cont)
opf_path = m.group(1) if m else None
print("opf:", opf_path)
if opf_path:
    opf = z.read(opf_path).decode("utf-8","replace")
    print("opf head:", opf[:1200].replace("\n"," "))
    for tag in ["dc:title","dc:creator","dc:language"]:
        mm = re.search(r"<%s[^>]*>(.*?)</%s>" % (tag, tag), opf, re.S)
        print(tag, "=>", repr(mm.group(1) if mm else None))
    print("manifest items:", len(re.findall(r"<item\b", opf)), "spine refs:", len(re.findall(r"<itemref\b", opf)))
    i = opf.find("<spine")
    print("spine snippet:", opf[i:i+600].replace("\n"," "))
    items = re.findall(r"<item\b[^>]*>", opf)
    from collections import Counter
    types = Counter(re.search(r'media-type="([^"]+)"', it).group(1) for it in items if re.search(r'media-type="([^"]+)"', it))
    print("media types:", dict(types))
    props = [it for it in items if 'properties=' in it]
    print("properties items:", len(props), props[:5])
