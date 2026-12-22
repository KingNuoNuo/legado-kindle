import zipfile, re
p = r"""C:\Users\svp\.minimax\v2\assets\2026\12\18\23-47-23-752-asset_20261218-234723-752_8dba72711fee_537621e2-极品公子 (烽火戏诸侯) (z-library.sk, 1lib.sk, z-lib.sk).epub"""
z = zipfile.ZipFile(p)
opf = z.read("OEBPS/content.opf").decode("utf-8","replace")
# ncx
m = re.search(r'<item\b[^>]*media-type="application/x-dtbncx\+xml"[^>]*>', opf)
print("ncx item:", m.group(0) if m else None)
for n in z.namelist():
    if n.endswith(".ncx") or n.endswith(".css"):
        print("file", n, z.getinfo(n).file_size)
ncx = z.read("OEBPS/toc.ncx").decode("utf-8","replace") if "OEBPS/toc.ncx" in z.namelist() else z.read([n for n in z.namelist() if n.endswith(".ncx")][0]).decode("utf-8","replace")
print("ncx head:", ncx[:1200].replace("\n"," "))
labels = re.findall(r"<text>(.*?)</text>", ncx)
print("ncx labels:", len(labels), labels[:15], labels[-5:])
srcs = re.findall(r'<content[^>]*src="([^"]+)"', ncx)
print("ncx srcs:", len(srcs), srcs[:10], srcs[-5:])
def show(name, lim=1600):
    if name not in z.namelist(): print("missing", name); return
    s = z.read(name).decode("utf-8","replace")
    print("=====", name, len(s)); print(s[:lim])
for n in ["OEBPS/Text/part1.xhtml","OEBPS/Text/zuopin.xhtml","OEBPS/Text/juan1.xhtml","OEBPS/Text/Chapter2.xhtml","OEBPS/Text/Chapter10.xhtml","OEBPS/Text/cover.xhtml"]:
    show(n)
